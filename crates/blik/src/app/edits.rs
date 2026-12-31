//! Edits that write to the file: rotate and crop, the same for many files, undo and redo.

use super::culling::CullAfter;
use crate::{style, App};
use blik_core::edit_undo::{EditUndo, SystemTrash};
use blik_core::history::{Action, Redo};
use blik_core::{
    batch, cull, edit_undo, write_transform_undoable, EditOp, EditOptions, ItemId, Mode, Orient,
    WriteOutcome,
};
use eframe::egui;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A bulk rotate / flip over the marked images on its worker thread (T-046, D-091).
pub(crate) struct BulkRun {
    rx: std::sync::mpsc::Receiver<BulkMsg>,
    op: EditOp,
    /// `reading` while the headers tell what each file needs (T-623), then `writing`.
    verb: &'static str,
    total: usize,
    done: usize,
}

enum BulkMsg {
    Progress,
    Sorted(Box<BulkPrompt>),
    Finished(Box<blik_core::BulkResult>),
}

/// An undo or a redo that reads and writes files, on its worker thread (T-623): of many turned pictures it takes as long
/// as the turning did.
pub(crate) struct UndoRun {
    rx: std::sync::mpsc::Receiver<UndoMsg>,
    verb: &'static str,
    total: usize,
    done: usize,
}

enum UndoMsg {
    Progress,
    /// The files are done; this puts it into the list and the history.
    Finished(Landing),
}

type Landing = Box<dyn FnOnce(&mut App) + Send>;

impl UndoRun {
    /// "undoing 3/300".
    pub(crate) fn words(&self) -> String {
        match self.total {
            0 | 1 => self.verb.to_string(),
            n => format!("{} {}/{n}", self.verb, self.done),
        }
    }
}

/// The count prompt before a bulk write, shown only when some JPEG cannot turn losslessly or some file lies elsewhere.
pub(crate) struct BulkPrompt {
    op: EditOp,
    /// Each with its list's turn.
    paths: Vec<(PathBuf, Orient)>,
    lossless: usize,
    reencode: usize,
    unsupported: usize,
    /// The files in other folders that links among them lead to (D-529).
    outside: Vec<PathBuf>,
}

impl BulkPrompt {
    fn asks(&self) -> bool {
        self.reencode > 0 || !self.outside.is_empty()
    }

    /// Whether there is more to agree to than what goes without a question.
    fn has_all(&self, fallback: bool) -> bool {
        self.reencode > 0 && fallback || !self.outside.is_empty()
    }

    /// The button for the rest.
    fn few(&self) -> &'static str {
        match (self.reencode > 0, self.outside.is_empty()) {
            (_, true) => "lossless only",
            (false, false) => "without the links",
            (true, false) => "lossless only, without the links",
        }
    }
}

/// A single write-back (rotate / flip / crop) on its worker thread (T-049): the write and its
/// fsync (T-030 F4) can take a second on a slow card.
pub(crate) struct EditRun {
    rx: std::sync::mpsc::Receiver<EditDone>,
    id: ItemId,
    /// The viewer rotation baked into the file; the landing takes it off the view.
    quarters: u8,
    started: Instant,
}

/// An edit of one picture and what was asked about it so far; the same key again is the yes.
pub(crate) struct Asked {
    id: ItemId,
    /// None = the crop.
    op: Option<EditOp>,
    /// A JPEG may be compressed anew.
    lossy: bool,
    /// The file in another folder that a link leads to (D-529).
    pub(crate) agreed: Vec<PathBuf>,
}

pub(crate) struct EditDone {
    pub(crate) asked: Asked,
    pub(crate) result: Result<(WriteOutcome, Option<EditUndo>), String>,
}

fn bulk_verb(op: EditOp) -> &'static str {
    match op {
        EditOp::RotateCW => "Rotate right",
        EditOp::RotateCCW => "Rotate left",
        EditOp::Rotate180 => "Rotate 180",
        EditOp::FlipHorizontal => "Flip horizontally",
        EditOp::FlipVertical => "Flip vertically",
    }
}

impl App {
    /// Rotate/flip the current image ON DISK (v0.6, `edit::write_transform`): what is on screen - the
    /// baked EXIF orientation plus the viewer's own rotation - composes with `op` into one lossless
    /// transform. On success the view rotation is reset (it is in the file now) and every cache holding
    /// the old pixels for this image is dropped so the re-decode shows the written file. The write runs
    /// on a worker (T-049) and lands in `poll_edit`.
    pub(crate) fn write_edit(&mut self, op: EditOp, ctx: &egui::Context) {
        if self.disk_busy() {
            return;
        }
        if self.bulk_busy() {
            return;
        }
        // Marked images (T-046, D-091): one bulk write instead of the one-image path below.
        let targets = self.playlist.action_targets();
        if targets.len() > 1 {
            self.start_bulk(op, &targets, ctx);
            return;
        }
        let Some(item) = self.playlist.current() else {
            return;
        };
        let id = item.id;
        let Some(path) = item.source.path().map(Path::to_path_buf) else {
            self.alert("write-back needs a file on disk".to_string());
            return;
        };
        // The grid shows thumbnails without the viewer's rotation, so only Viewer mode bakes it.
        let view_quarters = if self.mode == Mode::Viewer {
            self.view.rotation_quarters
        } else {
            0
        };
        let seen = item.source.turn().then(view_quarters.into());
        let asked = self.answered(id, Some(op));
        let options = self.edit_options();
        let policy = self.undo_policy;
        self.run_edit(id, view_quarters, ctx, move || {
            let options = EditOptions {
                allow_lossy: asked.lossy,
                agreed: &asked.agreed,
                ..options
            };
            let result = write_transform_undoable(&path, op, seen, &options, policy, &SystemTrash);
            EditDone { asked, result }
        });
    }

    /// `[edit]` as a write takes it; nothing is agreed to.
    fn edit_options(&self) -> EditOptions<'static> {
        EditOptions {
            keep_mtime: self.rotate_keeps_mtime,
            jpeg_lossy_fallback: self.jpeg_lossy_fallback,
            jpeg_fallback_quality: self.jpeg_fallback_quality,
            allow_lossy: false,
            agreed: &[],
        }
    }

    /// What this press agrees to: the SAME edit of the SAME picture a second time is the yes to what was asked.
    pub(crate) fn answered(&mut self, id: ItemId, op: Option<EditOp>) -> Asked {
        let same = |a: &Asked| a.id == id && a.op == op;
        self.asked.take().filter(same).unwrap_or(Asked {
            id,
            op,
            lossy: false,
            agreed: Vec::new(),
        })
    }

    /// Run one write-back on a worker (T-049); `quarters` = the view rotation it bakes in.
    pub(crate) fn run_edit(
        &mut self,
        id: ItemId,
        quarters: u8,
        ctx: &egui::Context,
        write: impl FnOnce() -> EditDone + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            blik_core::besteffort::send(&tx, write());
            ctx.request_repaint();
        });
        self.status = Some("writing ...".to_string());
        self.edit_run = Some(EditRun {
            rx,
            id,
            quarters,
            started: Instant::now(),
        });
    }

    /// A write-back landed: the view loses the rotation now in the file (only while that image is
    /// still shown; a rotation pressed meanwhile stays), the caches drop the old pixels, the undo
    /// record goes on the history.
    pub(crate) fn poll_edit(&mut self, ctx: &egui::Context) {
        let Some(run) = &self.edit_run else {
            return;
        };
        let done = match run.rx.try_recv() {
            Ok(done) => done,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.edit_run = None;
                self.alert("the write worker stopped".to_string());
                self.quit_if_asked(ctx);
                return;
            }
        };
        let (id, quarters, started) = (run.id, run.quarters, run.started);
        self.edit_run = None;
        if self.verbose {
            // The kind and the outcome only, never the file name (the owner tests on real photos).
            let what = done
                .asked
                .op
                .map_or("crop".to_string(), |op| format!("{op:?}"));
            let how = match &done.result {
                Ok((WriteOutcome::Done(_), _)) => "written",
                Ok((WriteOutcome::NeedsLossyConfirm(_), _)) => "asks to re-encode",
                Ok((WriteOutcome::LeadsOut(_), _)) => "asks about another folder",
                Err(_) => "refused",
            };
            println!(
                "blik: edit {what}: {how}, {:.0} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        let mut asked = done.asked;
        match done.result {
            Ok((WriteOutcome::Done(msg), rec)) => {
                if asked.op.is_none() {
                    self.crop = None;
                }
                if self.playlist.current_id() == Some(id) {
                    self.view.rotation_quarters = (self.view.rotation_quarters + 4 - quarters) % 4;
                }
                self.turns_written(&[id]);
                self.after_disk_edit(id);
                self.status = Some(self.record_edit_undo(rec, msg));
            }
            Ok((WriteOutcome::NeedsLossyConfirm(msg), _)) => {
                asked.lossy = true;
                self.ask_edit(asked, msg);
            }
            Ok((WriteOutcome::LeadsOut(file), _)) => {
                let folder = file.parent().unwrap_or(&file).display();
                let msg =
                    format!("a link: the file is in {folder} - press again to change it there");
                asked.agreed = vec![file];
                self.ask_edit(asked, msg);
            }
            Err(e) => self.alert(e),
        }
        self.quit_if_asked(ctx);
    }

    /// A question holds for the picture it was asked about, while that one is shown.
    fn ask_edit(&mut self, asked: Asked, msg: String) {
        if self.playlist.current_id() == Some(asked.id) {
            self.asked = Some(asked);
        }
        self.status = Some(msg);
    }

    /// Classify the marked files by header (T-046) on a worker: all lossless = write at once; otherwise the
    /// count prompt decides (Enter all / s lossless only / Esc).
    fn start_bulk(&mut self, op: EditOp, ids: &[ItemId], ctx: &egui::Context) {
        let those = self.playlist.those(ids).into_iter();
        let mut sorted = BulkPrompt {
            op,
            paths: those
                .filter_map(|(_, it)| Some((it.source.path()?.to_path_buf(), it.source.turn())))
                .collect(),
            lossless: 0,
            reencode: 0,
            unsupported: 0,
            outside: Vec::new(),
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let total = sorted.paths.len();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for (p, turn) in &sorted.paths {
                match blik_core::bulk_class(p, *turn, op) {
                    blik_core::BulkClass::Lossless | blik_core::BulkClass::Png => {
                        sorted.lossless += 1
                    }
                    blik_core::BulkClass::Reencode => sorted.reencode += 1,
                    blik_core::BulkClass::Unsupported(_) => sorted.unsupported += 1,
                }
                sorted.outside.extend(edit_undo::outside(p));
                blik_core::besteffort::send(&tx, BulkMsg::Progress);
                ctx.request_repaint();
            }
            blik_core::besteffort::send(&tx, BulkMsg::Sorted(Box::new(sorted)));
            ctx.request_repaint();
        });
        self.bulk = Some(BulkRun {
            rx,
            op,
            verb: "reading",
            total,
            done: 0,
        });
    }

    /// Write what was sorted on a worker; `all` = also what was asked about: the unaligned JPEGs, compressed anew, and the
    /// files that links lead to in other folders.
    fn run_bulk(&mut self, sorted: BulkPrompt, all: bool, ctx: &egui::Context) {
        if self.disk_busy() || self.bulk_busy() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let (op, total) = (sorted.op, sorted.paths.len());
        let options = self.edit_options();
        let policy = self.undo_policy;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tick = || {
                blik_core::besteffort::send(&tx, BulkMsg::Progress);
                ctx.request_repaint();
            };
            let options = EditOptions {
                agreed: if all { &sorted.outside } else { &[] },
                ..options
            };
            let paths = &sorted.paths;
            let r = blik_core::write_bulk(paths, op, &options, all, policy, &SystemTrash, &tick);
            blik_core::besteffort::send(&tx, BulkMsg::Finished(Box::new(r)));
            ctx.request_repaint();
        });
        let rotated = self.mode == Mode::Viewer && self.view.rotation_quarters != 0;
        self.status = Some(format!(
            "writing 0/{total} ...{}",
            if rotated {
                "  (the rotation on screen is not applied to selected pictures)"
            } else {
                ""
            }
        ));
        self.bulk = Some(BulkRun {
            rx,
            op,
            verb: "writing",
            total,
            done: 0,
        });
    }

    /// Drain the bulk worker: progress into the status line; at the end, the caches of the written
    /// files dropped and ONE history step for all of them.
    pub(crate) fn poll_bulk(&mut self, ctx: &egui::Context) {
        let Some(mut run) = self.bulk.take() else {
            return;
        };
        loop {
            match run.rx.try_recv() {
                Ok(BulkMsg::Progress) => {
                    run.done += 1;
                    self.status = Some(format!("{} {}/{} ...", run.verb, run.done, run.total));
                }
                Ok(BulkMsg::Sorted(sorted)) if !sorted.asks() => {
                    self.run_bulk(*sorted, false, ctx);
                    return;
                }
                Ok(BulkMsg::Sorted(sorted)) => {
                    self.bulk_prompt = Some(*sorted);
                    self.status = None;
                    return;
                }
                Ok(BulkMsg::Finished(r)) => {
                    let ids = self.listed(r.written.iter().chain(&r.again));
                    self.turns_written(&ids);
                    self.after_disk_edits(&ids.into_iter().collect());
                    let mut status = r.line(run.op);
                    if !r.records.is_empty() {
                        // The persisted single-edit record is no longer the newest action.
                        edit_undo::clear();
                        status.push_str("  (u to undo all)");
                        if let Some(n) = self.history.push(Action::Edits(r.records)) {
                            status = format!("{status}  ({n})");
                        }
                    }
                    self.status = Some(status);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert("rotating stopped: its worker ended".to_string());
                    return;
                }
            }
        }
        self.bulk = Some(run);
    }

    /// The bulk count prompt (keys handled with the other modals in `ui`).
    pub(crate) fn show_bulk_prompt(&mut self, ctx: &egui::Context) {
        let Some(p) = &self.bulk_prompt else {
            return;
        };
        let fallback = self.jpeg_lossy_fallback;
        let quality = self.jpeg_fallback_quality;
        let (has_all, few) = (p.has_all(fallback), p.few());
        let (mut all, mut only, mut cancel) = (false, false, false);
        let modal = style::modal(ctx, self.ui_id("bulk_prompt"), |ui| {
            ui.heading(format!(
                "{} {} images",
                bulk_verb(p.op),
                p.lossless + p.reencode + p.unsupported
            ));
            ui.label(format!(
                "{} lossless, {} need a re-encode at quality {quality} (size not aligned), {} not \
                 written back (format)",
                p.lossless, p.reencode, p.unsupported
            ));
            match p.outside.len() {
                0 => {}
                1 => drop(ui.label("One is a link to a file in another folder: that file changes")),
                n => drop(ui.label(format!(
                    "{n} are links to files in other folders: those files change"
                ))),
            }
            ui.horizontal(|ui| {
                if has_all {
                    all |= ui.button("Enter  all").clicked();
                }
                only |= ui.button(format!("s  {few}")).clicked();
                cancel |= ui.button("Esc  cancel").clicked();
            });
            if !fallback && p.reencode > 0 {
                ui.label("[edit] jpeg_lossy_fallback = false: the unaligned ones are skipped");
            }
        });
        if all || only {
            self.confirm_bulk(all, ctx);
        } else if cancel || modal.should_close() {
            self.bulk_prompt = None;
            self.status = Some("rotating cancelled".to_string());
        }
    }

    /// The answer to the count prompt. It can come after a drop in the tree started a move (D-107) or a command from
    /// elsewhere another write: the question stays then, until that one is done.
    pub(crate) fn confirm_bulk(&mut self, all: bool, ctx: &egui::Context) {
        let fallback = self.jpeg_lossy_fallback;
        if all && !(self.bulk_prompt.as_ref()).is_some_and(|p| p.has_all(fallback)) {
            return;
        }
        if self.disk_busy() || self.bulk_busy() {
            return;
        }
        if let Some(p) = self.bulk_prompt.take() {
            self.run_bulk(p, all, ctx);
        }
    }

    /// An on-disk edit is the newest action: its record (if any) goes on the history and is persisted
    /// (the newest edit survives a restart). Returns the status line.
    fn record_edit_undo(&mut self, rec: Option<EditUndo>, msg: String) -> String {
        let Some(rec) = rec else {
            edit_undo::clear();
            return msg;
        };
        let saved = edit_undo::save(&rec);
        let note = self.history.push(Action::Edit(rec));
        let mut out = match saved {
            Ok(()) => format!("{msg}  (u to undo)"),
            Err(e) => format!("{msg}  (u to undo until quit: {e})"),
        };
        if let Some(note) = note {
            out = format!("{out}  ({note})");
        }
        out
    }

    /// `u`: undo the newest action in the history. A cull op put back only in part stays on top (`u`
    /// retries the rest); an edit refused while its file is still unchanged stays too. What came back
    /// becomes redoable with `U`.
    pub(crate) fn undo(&mut self, ctx: &egui::Context) {
        let Some((action, attached)) = self.history.pop_undo() else {
            self.alert("nothing to undo".to_string());
            return;
        };
        match action {
            Action::Cull(op) => {
                let job = cull::plan_undo(&mut Some(op), attached);
                self.run_cull(job, CullAfter::Undo { attached }, ctx);
            }
            Action::Renamed { log, moves, kind } => {
                self.rename_undo(log, moves, kind, attached, ctx)
            }
            Action::Saved(saved) => self.undo_on_worker("undoing", 1, ctx, move |_| {
                let undone = blik_core::save::undo(&saved);
                Box::new(move |app| match undone {
                    Ok((msg, trashed)) => {
                        app.stamp_saved(&msg);
                        app.history.push_redo(Redo::Saved(trashed));
                        app.status = Some(msg);
                    }
                    Err(e) => {
                        app.stamp_saved(&format!("undo save failed: {e}"));
                        app.alert(e);
                    }
                })
            }),
            Action::Export(ex) => self.undo_on_worker("undoing", 1, ctx, move |_| {
                let (msg, _kept) = batch::undo_export(&ex.made);
                Box::new(move |app| {
                    app.stamp_saved(&format!("export undone {msg}"));
                    // Kept files changed since the export: they are the user's now, never retried.
                    app.history.push_redo(Redo::Export(batch::Export {
                        made: Vec::new(),
                        ..ex
                    }));
                    app.status = Some(msg);
                })
            }),
            Action::Edits(recs) => self.undo_on_worker("undoing", recs.len(), ctx, move |tick| {
                let (msg, reverses, retry) = edit_undo::undo_all(&recs, &SystemTrash, false, tick);
                let of = recs.len();
                Box::new(move |app| {
                    app.stamp_undo("undo edits", reverses.len(), of);
                    app.edits_reversed(&reverses, false);
                    if !retry.is_empty() {
                        app.history.push_back_failed(Action::Edits(retry), attached);
                    }
                    if !reverses.is_empty() {
                        app.history.push_redo(Redo::Edits(reverses));
                    }
                    app.status = Some(msg);
                })
            }),
            Action::Edit(rec) => self.undo_on_worker("undoing", 1, ctx, move |_| {
                let undone = edit_undo::undo(&rec, &SystemTrash, false);
                let again = undone.is_err() && rec.still_matches();
                if !again {
                    edit_undo::clear();
                }
                Box::new(move |app| {
                    app.stamp_undo("undo edit", undone.is_ok().into(), 1);
                    match undone {
                        Ok((msg, reverse)) => {
                            app.edits_reversed(&[rec], false);
                            app.history.push_redo(Redo::Edit(reverse));
                            app.status = Some(msg);
                        }
                        Err(e) => {
                            if again {
                                app.history.push_back_failed(Action::Edit(rec), attached);
                            }
                            app.alert(e);
                        }
                    }
                })
            }),
        }
    }

    /// `U`: redo what the last undo brought back (until a new action or a folder switch).
    pub(crate) fn redo(&mut self, ctx: &egui::Context) {
        let Some(r) = self.history.pop_redo() else {
            self.alert("nothing to redo".to_string());
            return;
        };
        match r {
            Redo::Cull(r) => {
                let job = cull::plan_redo(&self.playlist, &r, &self.companions);
                self.run_cull(job, CullAfter::Redo, ctx);
            }
            Redo::Renamed(moves, kind) => self.rename_redo(moves, kind, ctx),
            Redo::Saved(saved) => self.undo_on_worker("redoing", 1, ctx, move |_| {
                let redone = blik_core::save::redo(&saved);
                Box::new(move |app| match redone {
                    Ok((msg, back)) => {
                        app.stamp_saved(&msg);
                        app.redone(Action::Saved(back), msg);
                    }
                    Err(e) => app.alert(e),
                })
            }),
            Redo::Export(ex) => {
                if self.export.is_some() {
                    self.history.push_redo(Redo::Export(ex));
                    self.alert("an export is still running".to_string());
                } else {
                    self.run_export(ex.job, ex.items, true, ctx);
                }
            }
            Redo::Edits(recs) => self.undo_on_worker("redoing", recs.len(), ctx, move |tick| {
                let (msg, reverses, retry) = edit_undo::undo_all(&recs, &SystemTrash, true, tick);
                let of = recs.len();
                Box::new(move |app| {
                    app.stamp_undo("redo edits", reverses.len(), of);
                    app.edits_reversed(&reverses, true);
                    if !retry.is_empty() {
                        app.history.push_redo(Redo::Edits(retry));
                    }
                    if reverses.is_empty() {
                        app.status = Some(msg);
                    } else {
                        app.redone(Action::Edits(reverses), msg);
                    }
                })
            }),
            Redo::Edit(rec) => self.undo_on_worker("redoing", 1, ctx, move |_| {
                let redone = edit_undo::undo(&rec, &SystemTrash, true).map(|(msg, reverse)| {
                    let msg = match edit_undo::save(&reverse) {
                        Ok(()) => msg,
                        Err(e) => format!("{msg}  (u to undo until quit: {e})"),
                    };
                    (msg, reverse)
                });
                let again = redone.is_err() && rec.still_matches();
                Box::new(move |app| {
                    app.stamp_undo("redo edit", redone.is_ok().into(), 1);
                    match redone {
                        Ok((msg, reverse)) => {
                            app.edits_reversed(&[rec], true);
                            app.redone(Action::Edit(reverse), msg);
                        }
                        Err(e) => {
                            if again {
                                app.history.push_redo(Redo::Edit(rec));
                            }
                            app.alert(e);
                        }
                    }
                })
            }),
        }
    }

    /// Redone: it can be undone again, and what else can be redone stays.
    fn redone(&mut self, action: Action, msg: String) {
        self.status = Some(match self.history.push_keep_redo(action) {
            Some(note) => format!("{msg}  ({note})"),
            None => msg,
        });
    }

    /// `work` does what an undo or a redo does to `total` files, on a worker thread, and tells after each (T-623); what it
    /// returns then puts it into the list and the history, in [`Self::poll_undo`].
    fn undo_on_worker(
        &mut self,
        verb: &'static str,
        total: usize,
        ctx: &egui::Context,
        work: impl FnOnce(&dyn Fn()) -> Landing + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tick = || {
                blik_core::besteffort::send(&tx, UndoMsg::Progress);
                ctx.request_repaint();
            };
            let landing = work(&tick);
            blik_core::besteffort::send(&tx, UndoMsg::Finished(landing));
            ctx.request_repaint();
        });
        let run = UndoRun {
            rx,
            verb,
            total,
            done: 0,
        };
        self.status = Some(format!("{} ...", run.words()));
        self.undo_run = Some(run);
    }

    /// Drain the undo's worker: progress into the status line; at the end the result lands.
    pub(crate) fn poll_undo(&mut self, ctx: &egui::Context) {
        let Some(mut run) = self.undo_run.take() else {
            return;
        };
        loop {
            match run.rx.try_recv() {
                Ok(UndoMsg::Progress) => {
                    run.done += 1;
                    self.status = Some(format!("{} ...", run.words()));
                }
                Ok(UndoMsg::Finished(landing)) => {
                    landing(self);
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.undo_run = Some(run);
                    return;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert(format!("{}: its worker stopped", run.verb));
                    break;
                }
            }
        }
        self.quit_if_asked(ctx);
    }

    /// `--verbose`: what became of a save or an export.
    fn stamp_saved(&self, what: &str) {
        if self.verbose {
            println!("blik: {what}");
        }
    }

    /// `--verbose`: `blik: undo edit: 1/1 back` - counts only, no file names.
    fn stamp_undo(&self, what: &str, back: usize, of: usize) {
        if self.verbose {
            println!("blik: {what}: {back}/{of} back");
        }
    }

    /// The items that show one of these files.
    fn listed<'a>(&self, paths: impl Iterator<Item = &'a PathBuf>) -> Vec<ItemId> {
        let found = self.playlist.with_files(paths.map(PathBuf::as_path));
        found.into_iter().map(|(_, id)| id).collect()
    }

    /// Writes were undone, or done `again`: each picture's turn by the list follows (T-553), its old pixels go.
    fn edits_reversed(&mut self, recs: &[EditUndo], again: bool) {
        let paths: Vec<PathBuf> = recs.iter().map(|r| r.path().to_path_buf()).collect();
        let ids = self.listed(paths.iter());
        let mut turned = HashMap::new();
        for (_, it) in self.playlist.those(&ids) {
            let now = it.source.turn();
            let then = if again {
                self.turns.redone(it.id, now)
            } else {
                self.turns.undone(it.id, now)
            };
            if let Some(turn) = then.filter(|turn| *turn != now) {
                turned.insert(it.id, it.source.clone().turned(turn));
            }
        }
        self.playlist.set_sources(turned);
        self.after_disk_edits(&ids.into_iter().collect());
    }

    /// What was seen of these is in their files now, their list's turns too (T-553).
    fn turns_written(&mut self, ids: &[ItemId]) {
        let mut plain = HashMap::new();
        for (_, it) in self.playlist.those(ids) {
            let turn = it.source.turn();
            self.turns.written(it.id, turn);
            if turn != Orient::IDENTITY {
                plain.insert(it.id, it.source.clone().turned(Orient::IDENTITY));
            }
        }
        self.playlist.set_sources(plain);
    }

    /// After a successful on-disk edit of image `id`: drop every cache holding the old pixels and
    /// re-center prefetch, so the next frame re-decodes the written file.
    pub(crate) fn after_disk_edit(&mut self, id: ItemId) {
        self.after_disk_edits(&HashSet::from([id]));
    }

    /// The same for many, and the prefetch re-centered once.
    pub(crate) fn after_disk_edits(&mut self, ids: &HashSet<ItemId>) {
        if ids.is_empty() {
            return;
        }
        self.drop_decoded(ids);
        for id in ids {
            self.grid_shape.edited(*id);
            self.marked_size.edited(*id);
        }
        self.file_facts.edited(ids);
        self.filter_edited(ids);
        self.loupe_full = None;
        if self.tex_key.is_some_and(|(k, _, _)| ids.contains(&k)) {
            self.tex = None;
            self.tiles = None;
            self.tex_key = None;
        }
        self.refocus();
    }

    /// Nothing decoded of these is kept.
    pub(crate) fn drop_decoded(&mut self, ids: &HashSet<ItemId>) {
        self.prefetch.forget_all(ids);
        self.thumbs.forget_all(ids);
        for id in ids {
            self.grid_tex.remove(id);
        }
        self.panes_edited(ids);
    }
}
