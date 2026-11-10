//! F2, rename from the GUI (T-227, D-281, DESIGN 28): the marked (else the shown) pictures by
//! `[organize] rename_pattern`. A worker plans (`organize::plan_with`, which reads EXIF and lists the
//! folders), the plan waits on the status line for Enter (any other key drops it), a worker carries
//! it out (`organize::apply`, its undo log beside `blik rename`'s), and u / U undo and redo it.

use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use eframe::egui;

use blik_core::history::{Action, Redo};
use blik_core::organize::{self, Move, Plan};
use blik_core::Source;

use crate::App;

/// Where F2's rename stands.
pub(crate) enum RenameRun {
    /// A worker plans it.
    Planning(Receiver<Plan>),
    /// The plan waits on the status line for Enter.
    Ready(Plan, String),
    /// A worker moves the files (an apply, a redo or an undo).
    Working(Receiver<Done>),
}

/// What a worker finished.
pub(crate) enum Done {
    Applied {
        plan: Plan,
        log: PathBuf,
        result: Result<organize::Applied, String>,
        redo: bool,
    },
    Undone {
        log: PathBuf,
        moves: Vec<Move>,
        result: Result<organize::Undone, String>,
        attached: bool,
    },
}

impl App {
    /// F2: plan the rename of the marked (else the shown) pictures on a worker.
    pub(crate) fn rename_marked(&mut self, ctx: &egui::Context) {
        if self.rename.is_some() {
            self.alert("rename: still busy with the last one");
            return;
        }
        if self.disk_busy() || self.batch_busy() {
            return;
        }
        let targets = self.playlist.action_targets();
        let paths: Vec<PathBuf> = targets
            .iter()
            .filter_map(|id| self.playlist.get(*id))
            .filter_map(|it| match &it.source {
                Source::File(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        if paths.is_empty() {
            self.alert("rename: nothing to rename (it renames files on disk)");
            return;
        }
        let pattern = self.rename_pattern.clone();
        let wants_genre = organize::wants_genre(&pattern);
        if wants_genre && !self.genre_on {
            self.alert("rename: {genre} in [organize] rename_pattern needs the genre plugin, which is off ([plugins] wasm, genre)");
            return;
        }
        let rule = self.companions.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-rename".into())
            .spawn(move || {
                let inputs: Vec<organize::Input> = paths
                    .into_iter()
                    .map(|path| {
                        let base = path.parent().unwrap_or(Path::new("/")).to_path_buf();
                        organize::Input { path, base }
                    })
                    .collect();
                let kind = organize::Kind::Rename { pattern };
                let plan = plan_on_worker(&inputs, &kind, &rule, wants_genre);
                if tx.send(plan).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => {
                self.status = Some(format!("rename: planning {} ...", targets.len()));
                self.rename = Some(RenameRun::Planning(rx));
            }
            Err(e) => self.alert(format!("rename: cannot start: {e}")),
        }
    }

    /// The plan waits for Enter: the key loop gives it every key.
    pub(crate) fn rename_waits(&self) -> bool {
        matches!(self.rename, Some(RenameRun::Ready(..)))
    }

    /// A key while the plan waits: Enter renames, anything else drops it.
    pub(crate) fn rename_key(&mut self, enter: bool, ctx: &egui::Context) {
        let Some(RenameRun::Ready(plan, _)) = self.rename.take() else {
            return;
        };
        if !enter {
            self.status = Some("rename cancelled".into());
            if self.verbose {
                println!("blik: rename cancelled");
            }
            return;
        }
        self.rename_apply(plan, false, ctx);
    }

    /// Carry out `plan` on a worker with a new undo log.
    fn rename_apply(&mut self, plan: Plan, redo: bool, ctx: &egui::Context) {
        let Some(dir) = organize::log_dir() else {
            self.alert("rename: no state folder for the undo log (set XDG_STATE_HOME or HOME)");
            return;
        };
        let log = organize::new_log_path(&dir, "rename");
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-rename".into())
            .spawn(move || {
                let result = organize::apply(&plan, &log, "rename");
                let done = Done::Applied {
                    plan,
                    log,
                    result,
                    redo,
                };
                if tx.send(done).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => {
                self.status = Some("renaming ...".into());
                self.rename = Some(RenameRun::Working(rx));
            }
            Err(e) => self.alert(format!("rename: cannot start: {e}")),
        }
    }

    /// u on a rename: reverse its log on a worker.
    pub(crate) fn rename_undo(
        &mut self,
        log: PathBuf,
        moves: Vec<Move>,
        attached: bool,
        ctx: &egui::Context,
    ) {
        if self.rename.is_some() {
            self.history
                .push_back_failed(Action::Renamed { log, moves }, attached);
            self.alert("rename: still busy with the last one");
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-rename".into())
            .spawn(move || {
                let result = organize::undo(&log);
                let done = Done::Undone {
                    log,
                    moves,
                    result,
                    attached,
                };
                if tx.send(done).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => {
                self.status = Some("undoing the rename ...".into());
                self.rename = Some(RenameRun::Working(rx));
            }
            Err(e) => self.alert(format!("rename: cannot start the undo: {e}")),
        }
    }

    /// U on an undone rename: the same moves again, with a new log.
    pub(crate) fn rename_redo(&mut self, moves: Vec<Move>, ctx: &egui::Context) {
        if self.rename.is_some() {
            self.history.push_redo(Redo::Renamed(moves));
            self.alert("rename: still busy with the last one");
            return;
        }
        self.rename_apply(organize::plan_of(moves), true, ctx);
    }

    /// Each frame: the plan or the moves when a worker ends; the plan's line stays on the status line
    /// while it waits.
    pub(crate) fn poll_rename(&mut self) {
        match self.rename.take() {
            None => {}
            Some(RenameRun::Ready(plan, line)) => {
                self.status = Some(line.clone());
                self.rename = Some(RenameRun::Ready(plan, line));
            }
            Some(RenameRun::Planning(rx)) => match rx.try_recv() {
                Ok(plan) => self.rename_planned(plan),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.rename = Some(RenameRun::Planning(rx));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert("rename: the plan stopped");
                }
            },
            Some(RenameRun::Working(rx)) => match rx.try_recv() {
                Ok(done) => self.rename_done(done),
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    self.rename = Some(RenameRun::Working(rx));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.alert("rename: the worker stopped");
                }
            },
        }
    }

    fn rename_planned(&mut self, plan: Plan) {
        if let Some(e) = &plan.genre_error {
            self.alert(format!(
                "rename: the genre plugin gave no word for {} pictures (skipped): {e}",
                plan.no_genre
            ));
        }
        let Some(line) = organize::rename_line(&plan) else {
            let skipped = organize::skipped_line(&plan);
            let line = if skipped.is_empty() {
                "rename: nothing to rename".to_string()
            } else {
                format!("rename: nothing to rename, {skipped}")
            };
            if self.verbose {
                println!("blik: {line}");
            }
            self.status = Some(line);
            return;
        };
        if self.verbose {
            let companions = plan.moves.iter().filter(|m| m.companion).count();
            let first = plan.moves.iter().find(|m| !m.companion);
            println!(
                "blik: rename plan {} images {companions} companions{}",
                plan.images,
                first.map_or(String::new(), |m| format!(
                    ": {} -> {}",
                    file_name(&m.from),
                    file_name(&m.to)
                ))
            );
        }
        self.status = Some(line.clone());
        self.rename = Some(RenameRun::Ready(plan, line));
    }

    fn rename_done(&mut self, done: Done) {
        match done {
            Done::Applied {
                plan,
                log,
                result,
                redo,
            } => match result {
                Ok(applied) => {
                    let failed: std::collections::HashSet<&Path> =
                        applied.failed.iter().map(|(p, _)| p.as_path()).collect();
                    let moved: Vec<Move> = plan
                        .moves
                        .into_iter()
                        .filter(|m| !failed.contains(m.from.as_path()))
                        .collect();
                    for m in moved.iter().filter(|m| !m.companion) {
                        self.follow_rename(&m.from, &m.to);
                    }
                    if self.verbose {
                        println!(
                            "blik: rename applied {} moved {} failed",
                            applied.moved,
                            applied.failed.len()
                        );
                    }
                    let mut line = format!("renamed {} files", applied.moved);
                    if let Some((p, e)) = applied.failed.first() {
                        line = format!(
                            "{line}, {} failed ({}: {e})",
                            applied.failed.len(),
                            file_name(p)
                        );
                    }
                    if applied.moved > 0 {
                        let action = Action::Renamed { log, moves: moved };
                        let note = if redo {
                            self.history.push_keep_redo(action)
                        } else {
                            self.history.push(action)
                        };
                        line = format!("{line}  (u to undo)");
                        if let Some(n) = note {
                            line = format!("{line}  ({n})");
                        }
                    }
                    if applied.failed.is_empty() {
                        self.status = Some(line);
                    } else {
                        self.alert(line);
                    }
                }
                Err(e) => self.alert(format!("rename: {e}")),
            },
            Done::Undone {
                log,
                moves,
                result,
                attached,
            } => match result {
                Ok(undone) => {
                    for m in moves.iter().filter(|m| !m.companion) {
                        if m.from.exists() && !m.to.exists() {
                            self.follow_rename(&m.to, &m.from);
                        }
                    }
                    if self.verbose {
                        println!(
                            "blik: rename undone {} restored {} refused",
                            undone.restored,
                            undone.refused.len()
                        );
                    }
                    if undone.complete {
                        self.history.push_redo(Redo::Renamed(moves));
                        self.status = Some(format!("rename undone: {} back", undone.restored));
                    } else {
                        let why = undone
                            .refused
                            .first()
                            .map_or(String::new(), |(p, e)| format!(" ({}: {e})", file_name(p)));
                        self.history
                            .push_back_failed(Action::Renamed { log, moves }, attached);
                        self.alert(format!(
                            "rename undone in part: {} back, {} refused{why}; u tries again",
                            undone.restored,
                            undone.refused.len()
                        ));
                    }
                }
                Err(e) => {
                    self.history
                        .push_back_failed(Action::Renamed { log, moves }, attached);
                    self.alert(format!("rename undo: {e}"));
                }
            },
        }
    }

    /// The list's picture at `from` is at `to` now: its source follows, its caches forget it.
    fn follow_rename(&mut self, from: &Path, to: &Path) {
        let id = self
            .playlist
            .items()
            .iter()
            .find(|it| it.source.path() == Some(from))
            .map(|it| it.id);
        if let Some(id) = id {
            self.playlist.set_source(id, Source::File(to.to_path_buf()));
            self.after_disk_edit(id);
        }
    }
}

fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(
        || p.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The plan, with the genre plugin when the pattern names `{genre}` (T-094).
fn plan_on_worker(
    inputs: &[organize::Input],
    kind: &organize::Kind,
    rule: &blik_core::fileops::CompanionRule,
    wants_genre: bool,
) -> Plan {
    #[cfg(feature = "wasm")]
    if wants_genre {
        let runtime = blik_core::plugin::Runtime::new();
        let genre = |fields: &str| -> Result<String, String> {
            match &runtime {
                Ok(rt) => rt.genre(fields).map(|o| o.value).map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            }
        };
        return organize::plan_with(inputs, kind, false, rule, Some(&genre));
    }
    let _ = wants_genre;
    organize::plan_with(inputs, kind, false, rule, None)
}
