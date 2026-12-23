//! Culling: moving, copying and trashing files into the numbered targets, one worker thread, and what follows its answer.

use crate::App;
use blik_core::history::{Action, Redo};
use blik_core::{cull, ItemId};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A cull op - move / copy / trash, or its undo or redo - on its worker thread (T-049, D-107): a
/// move to another drive is a full copy, so the window keeps drawing while it runs. The list and
/// the history change when the result lands (`poll_cull`).
pub(crate) struct CullRun {
    rx: std::sync::mpsc::Receiver<CullMsg>,
    pub(crate) verb: &'static str,
    pub(crate) total: usize,
    pub(crate) done: usize,
    after: CullAfter,
    /// For the `--verbose` line at the landing: how long it ran, and the longest frame meanwhile
    /// (the T-049 proof: the file work no longer runs inside a frame).
    started: Instant,
    longest_frame: Duration,
}

enum CullMsg {
    /// One image done (any outcome).
    Progress,
    Finished(Box<cull::CullDone>),
}

/// What the landing does besides `cull::apply`.
pub(crate) enum CullAfter {
    /// A key: the new record goes on the history.
    Act,
    /// A drag onto a tree folder: also re-read the two folders.
    Drop { dir: PathBuf, n: usize },
    /// `u`: what could not come back returns to the history, what did becomes redoable.
    Undo { attached: bool },
    /// `U`: the new record keeps the rest of the redo chain.
    Redo,
}

impl App {
    /// Images dropped on a tree folder: move (or copy, shift held) them there through the same cull
    /// code as the digit keys, then re-read the folders whose contents changed. Not gated by the cull
    /// arm-lock: a drag onto a folder is a deliberate gesture; the lock guards accidental digit presses.
    pub(crate) fn drop_onto(
        &mut self,
        dir: &Path,
        ids: &[ItemId],
        copy: bool,
        ctx: &egui::Context,
    ) {
        self.send_to(dir, ids, copy, "dropped, u to undo", ctx);
    }

    /// Move or copy `ids` into a folder that is no target: dropped on the tree, or picked in the file
    /// picker from the right-click menu (T-507).
    pub(crate) fn send_to(
        &mut self,
        dir: &Path,
        ids: &[ItemId],
        copy: bool,
        hint: &str,
        ctx: &egui::Context,
    ) {
        if self.disk_busy() || self.batch_busy() {
            return;
        }
        let job = cull::plan_send(&self.playlist, ids, dir, copy, hint, &self.companions);
        let after = CullAfter::Drop {
            dir: dir.to_path_buf(),
            n: ids.len(),
        };
        self.run_cull(job, after, ctx);
    }

    /// Run a planned cull op on a worker (T-049, D-107); `Err` (nothing to do on disk: "no
    /// image", an unset slot) is said at once.
    pub(crate) fn run_cull(
        &mut self,
        job: Result<cull::CullJob, cull::Outcome>,
        after: CullAfter,
        ctx: &egui::Context,
    ) {
        let job = match job {
            Ok(job) => job,
            Err(o) => {
                self.apply_outcome(o);
                return;
            }
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let (verb, total) = (job.verb(), job.len());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tick = || {
                blik_core::besteffort::send(&tx, CullMsg::Progress);
                ctx.request_repaint();
            };
            let done = job.run(&tick);
            blik_core::besteffort::send(&tx, CullMsg::Finished(Box::new(done)));
            ctx.request_repaint();
        });
        self.status = Some(format!("{verb} 0/{total} ..."));
        self.cull = Some(CullRun {
            rx,
            verb,
            total,
            done: 0,
            after,
            started: Instant::now(),
            longest_frame: Duration::ZERO,
        });
    }

    /// Drain the cull worker: progress into the status line; at the end the result lands in the list
    /// and the history.
    pub(crate) fn poll_cull(&mut self, ctx: &egui::Context) {
        let Some(mut run) = self.cull.take() else {
            return;
        };
        run.longest_frame = run.longest_frame.max(self.frame_start.elapsed());
        loop {
            match run.rx.try_recv() {
                Ok(CullMsg::Progress) => {
                    run.done += 1;
                    self.status = Some(format!("{} {}/{} ...", run.verb, run.done, run.total));
                }
                Ok(CullMsg::Finished(done)) => {
                    if self.verbose {
                        println!(
                            "blik: cull {} {}: {:.0} ms, longest frame {:.1} ms",
                            run.verb,
                            run.total,
                            run.started.elapsed().as_secs_f64() * 1000.0,
                            run.longest_frame.as_secs_f64() * 1000.0
                        );
                    }
                    self.land_cull(*done, run.after);
                    self.quit_if_asked(ctx);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert(format!(
                        "the {} worker stopped - reopen the folder, the list may name files it moved",
                        run.verb
                    ));
                    self.quit_if_asked(ctx);
                    return;
                }
            }
        }
        self.cull = Some(run);
    }

    fn land_cull(&mut self, done: cull::CullDone, after: CullAfter) {
        let (mut o, redo) = cull::apply(&mut self.playlist, &mut self.last_undo, done);
        match after {
            CullAfter::Act => self.apply_outcome(o),
            CullAfter::Drop { dir, n } => {
                if self.verbose {
                    println!("blik: drop {n} -> {}: {}", dir.display(), o.status);
                }
                self.apply_outcome(o);
                self.tree.refresh_dir(&dir);
                let cur = self.cur_dir.clone();
                self.tree.refresh_dir(&cur);
            }
            CullAfter::Undo { attached } => {
                // What did not come back stays on top (`u` retries it), not as a new action.
                if let Some(failed) = self.last_undo.take() {
                    self.history
                        .push_back_failed(Action::Cull(failed), attached);
                }
                if let Some(r) = redo {
                    self.history.push_redo(Redo::Cull(r));
                }
                if !attached {
                    o.status = format!("{}  (back on disk - not in this folder)", o.status);
                }
                self.apply_outcome(o);
            }
            CullAfter::Redo => {
                let mut status = o.status.clone();
                if let Some(op) = self.last_undo.take() {
                    if let Some(note) = self.history.push_keep_redo(Action::Cull(op)) {
                        status = format!("{status}  ({note})");
                    }
                }
                self.apply_outcome(cull::Outcome { status, ..o });
            }
        }
    }

    /// Set cull target slot `n` (1..=9) to `dir` at runtime (a tree digit or the row menu).
    pub(crate) fn set_target(&mut self, n: u8, dir: PathBuf) {
        let n = n.clamp(1, 9);
        self.status = Some(format!("target {n} = {}", dir.display()));
        if self.verbose {
            println!("blik: target {n} = {}", dir.display());
        }
        self.targets[(n - 1) as usize] = Some(dir);
    }

    /// Apply a cull [`Outcome`](cull::Outcome): forget cached decodes for ids whose file came back (an undo
    /// restored it - a cached FAILURE would otherwise pin a "read error" on a file that now exists), record
    /// the status line, and if the CURRENT image changed reset the view + prefetch for it; otherwise only
    /// re-center the prefetch window (the neighbours moved). `forget` runs before `refocus` so the one
    /// `set_want` the refocus issues is what wakes the worker for the re-decode.
    fn apply_outcome(&mut self, o: cull::Outcome) {
        // A cull op that recorded an undo is the newest action in the history.
        let mut status = o.status;
        if let Some(op) = self.last_undo.take() {
            if let Some(note) = self.history.push(Action::Cull(op)) {
                status = format!("{status}  ({note})");
            }
        }
        for id in &o.invalidated_ids {
            self.prefetch.forget(*id);
            self.thumbs.forget(*id);
            self.loupe_full = None;
        }
        self.status = Some(status);
        if o.changed {
            self.on_current_changed();
        } else {
            self.refocus();
        }
    }

    /// The cull arm-lock: returns whether the digit move/copy keys may fire, setting a "locked" status when
    /// they may not. Trash/Delete/Undo do not call this - only the accident-prone 1-9 sends are gated.
    pub(crate) fn cull_gate(&mut self) -> bool {
        if !self.cull_armed {
            self.alert("cull locked - press c to arm".to_string());
        }
        self.cull_armed
    }
}
