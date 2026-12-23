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
use std::path::{Path, PathBuf};
use std::time::Instant;

/// A bulk rotate / flip over the marked images on its worker thread (T-046, D-091).
pub(crate) struct BulkRun {
    rx: std::sync::mpsc::Receiver<BulkMsg>,
    op: EditOp,
    total: usize,
    done: usize,
}

enum BulkMsg {
    Progress,
    Finished(Box<blik_core::BulkResult>),
}

/// The count prompt before a bulk write, shown only when some JPEG cannot turn losslessly.
pub(crate) struct BulkPrompt {
    op: EditOp,
    /// Each with its list's turn.
    paths: Vec<(PathBuf, Orient)>,
    lossless: usize,
    reencode: usize,
    unsupported: usize,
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

pub(crate) enum EditDone {
    Transform {
        op: EditOp,
        result: Result<(WriteOutcome, Option<EditUndo>), String>,
    },
    Crop(Result<(String, Option<EditUndo>), String>),
}

fn bulk_verb(op: EditOp) -> &'static str {
    match op {
        EditOp::RotateCW => "Rotate CW",
        EditOp::RotateCCW => "Rotate CCW",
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
        if self.bulk.is_some() {
            self.alert("a bulk rotate / flip is still running".to_string());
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
        // A second press of the SAME op on the SAME image confirms a pending lossy re-encode.
        let seen = item.source.turn().then(view_quarters.into());
        let allow_lossy = self.pending_lossy == Some((id, op));
        self.pending_lossy = None;
        let options = EditOptions {
            keep_mtime: self.rotate_keeps_mtime,
            jpeg_lossy_fallback: self.jpeg_lossy_fallback,
            jpeg_fallback_quality: self.jpeg_fallback_quality,
            allow_lossy,
        };
        let policy = self.undo_policy;
        self.run_edit(id, view_quarters, ctx, move || EditDone::Transform {
            op,
            result: write_transform_undoable(&path, op, seen, &options, policy, &SystemTrash),
        });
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
            let (what, how) = match &done {
                EditDone::Transform { op, result } => (
                    format!("{op:?}"),
                    match result {
                        Ok((WriteOutcome::Done(_), _)) => "written",
                        Ok((WriteOutcome::NeedsLossyConfirm(_), _)) => "asks to re-encode",
                        Err(_) => "refused",
                    },
                ),
                EditDone::Crop(result) => (
                    "crop".to_string(),
                    if result.is_ok() { "written" } else { "refused" },
                ),
            };
            println!(
                "blik: edit {what}: {how}, {:.0} ms",
                started.elapsed().as_secs_f64() * 1000.0
            );
        }
        let wrote = |app: &mut Self, msg: String, rec: Option<EditUndo>| {
            if app.playlist.current_id() == Some(id) {
                app.view.rotation_quarters = (app.view.rotation_quarters + 4 - quarters) % 4;
            }
            app.turn_written(id);
            app.after_disk_edit(id);
            app.status = Some(app.record_edit_undo(rec, msg));
        };
        match done {
            EditDone::Transform { op, result } => match result {
                Ok((WriteOutcome::Done(msg), rec)) => wrote(self, msg, rec),
                Ok((WriteOutcome::NeedsLossyConfirm(msg), _)) => {
                    self.pending_lossy = Some((id, op));
                    self.status = Some(msg);
                }
                Err(e) => self.alert(e),
            },
            EditDone::Crop(result) => match result {
                Ok((msg, rec)) => {
                    self.crop = None;
                    wrote(self, msg, rec);
                }
                Err(e) => self.alert(e),
            },
        }
        self.quit_if_asked(ctx);
    }

    /// Classify the marked files by header (T-046): all lossless = write at once; otherwise the
    /// count prompt decides (Enter all / s lossless only / Esc).
    fn start_bulk(&mut self, op: EditOp, ids: &[ItemId], ctx: &egui::Context) {
        let paths: Vec<(PathBuf, Orient)> = ids
            .iter()
            .filter_map(|id| self.playlist.get(*id))
            .filter_map(|it| Some((it.source.path()?.to_path_buf(), it.source.turn())))
            .collect();
        let (mut lossless, mut reencode, mut unsupported) = (0, 0, 0);
        for (p, turn) in &paths {
            match blik_core::bulk_class(p, *turn, op) {
                blik_core::BulkClass::Lossless | blik_core::BulkClass::Png => lossless += 1,
                blik_core::BulkClass::Reencode => reencode += 1,
                blik_core::BulkClass::Unsupported(_) => unsupported += 1,
            }
        }
        if reencode == 0 {
            self.run_bulk(op, paths, false, ctx);
        } else {
            self.bulk_prompt = Some(BulkPrompt {
                op,
                paths,
                lossless,
                reencode,
                unsupported,
            });
        }
    }

    /// Write `op` into `paths` on a worker; `lossy` = re-encode the unaligned JPEGs too.
    fn run_bulk(
        &mut self,
        op: EditOp,
        paths: Vec<(PathBuf, Orient)>,
        lossy: bool,
        ctx: &egui::Context,
    ) {
        // The count prompt can be answered after a tree drop started a move (D-107).
        if self.disk_busy() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let total = paths.len();
        let options = EditOptions {
            keep_mtime: self.rotate_keeps_mtime,
            jpeg_lossy_fallback: self.jpeg_lossy_fallback,
            jpeg_fallback_quality: self.jpeg_fallback_quality,
            allow_lossy: false,
        };
        let policy = self.undo_policy;
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let tick = || {
                blik_core::besteffort::send(&tx, BulkMsg::Progress);
                ctx.request_repaint();
            };
            let r = blik_core::write_bulk(&paths, op, &options, lossy, policy, &SystemTrash, &tick);
            blik_core::besteffort::send(&tx, BulkMsg::Finished(Box::new(r)));
            ctx.request_repaint();
        });
        let rotated = self.mode == Mode::Viewer && self.view.rotation_quarters != 0;
        self.status = Some(format!(
            "writing 0/{total} ...{}",
            if rotated {
                "  (the view rotation is not applied to a marked set)"
            } else {
                ""
            }
        ));
        self.bulk = Some(BulkRun {
            rx,
            op,
            total,
            done: 0,
        });
    }

    /// Drain the bulk worker: progress into the status line; at the end, the caches of the written
    /// files dropped and ONE history step for all of them.
    pub(crate) fn poll_bulk(&mut self) {
        let Some(mut run) = self.bulk.take() else {
            return;
        };
        loop {
            match run.rx.try_recv() {
                Ok(BulkMsg::Progress) => {
                    run.done += 1;
                    self.status = Some(format!("writing {}/{} ...", run.done, run.total));
                }
                Ok(BulkMsg::Finished(r)) => {
                    for p in &r.written {
                        if let Some(id) = self.listed(p) {
                            self.turn_written(id);
                            self.after_disk_edit(id);
                        }
                    }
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
                    self.alert("the bulk rotate worker stopped".to_string());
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
        let (mut all, mut only, mut cancel) = (false, false, false);
        let modal = style::modal(ctx, self.ui_id("bulk_prompt"), |ui| {
            ui.heading(format!(
                "{} {} images",
                bulk_verb(p.op),
                p.lossless + p.reencode + p.unsupported
            ));
            ui.label(format!(
                "{} lossless, {} need a re-encode at quality {quality} (not MCU-aligned), {} not \
                 written back (format)",
                p.lossless, p.reencode, p.unsupported
            ));
            ui.horizontal(|ui| {
                if fallback {
                    all |= ui.button("Enter  all").clicked();
                }
                only |= ui.button("s  lossless only").clicked();
                cancel |= ui.button("Esc  cancel").clicked();
            });
            if !fallback {
                ui.label("[edit] jpeg_lossy_fallback = false: the unaligned ones are skipped");
            }
        });
        if all || only {
            self.confirm_bulk(all, ctx);
        } else if cancel || modal.should_close() {
            self.bulk_prompt = None;
            self.status = Some("bulk rotate / flip cancelled".to_string());
        }
    }

    pub(crate) fn confirm_bulk(&mut self, lossy: bool, ctx: &egui::Context) {
        if let Some(p) = self.bulk_prompt.take() {
            self.run_bulk(p.op, p.paths, lossy && self.jpeg_lossy_fallback, ctx);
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
            Action::Saved(saved) => match blik_core::save::undo(&saved) {
                Ok((msg, trashed)) => {
                    if self.verbose {
                        println!("blik: {msg}");
                    }
                    self.history.push_redo(Redo::Saved(trashed));
                    self.status = Some(msg);
                }
                Err(e) => {
                    if self.verbose {
                        println!("blik: undo save failed: {e}");
                    }
                    self.alert(e);
                }
            },
            Action::Export(ex) => {
                let (msg, _kept) = batch::undo_export(&ex.made);
                if self.verbose {
                    println!("blik: export undone {msg}");
                }
                // Kept files changed since the export: they are the user's now, never retried.
                self.history.push_redo(Redo::Export(batch::Export {
                    made: Vec::new(),
                    ..ex
                }));
                self.status = Some(msg);
            }
            Action::Edits(recs) => {
                let (msg, reverses, retry) = edit_undo::undo_all(&recs, &SystemTrash, false);
                self.stamp_undo("undo edits", reverses.len(), recs.len());
                for r in &reverses {
                    self.edit_reversed(r.path(), false);
                }
                if !retry.is_empty() {
                    self.history
                        .push_back_failed(Action::Edits(retry), attached);
                }
                if !reverses.is_empty() {
                    self.history.push_redo(Redo::Edits(reverses));
                }
                self.status = Some(msg);
            }
            Action::Edit(rec) => match edit_undo::undo(&rec, &SystemTrash, false) {
                Ok((msg, reverse)) => {
                    self.stamp_undo("undo edit", 1, 1);
                    edit_undo::clear();
                    self.edit_reversed(rec.path(), false);
                    self.history.push_redo(Redo::Edit(reverse));
                    self.status = Some(msg);
                }
                Err(e) => {
                    self.stamp_undo("undo edit", 0, 1);
                    if rec.still_matches() {
                        self.history.push_back_failed(Action::Edit(rec), attached);
                    } else {
                        edit_undo::clear();
                    }
                    self.alert(e);
                }
            },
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
            Redo::Saved(saved) => match blik_core::save::redo(&saved) {
                Ok((msg, back)) => {
                    if self.verbose {
                        println!("blik: {msg}");
                    }
                    let note = self.history.push_keep_redo(Action::Saved(back));
                    self.status = Some(match note {
                        Some(n) => format!("{msg}  ({n})"),
                        None => msg,
                    });
                }
                Err(e) => self.alert(e),
            },
            Redo::Export(ex) => {
                if self.export.is_some() {
                    self.history.push_redo(Redo::Export(ex));
                    self.alert("an export is still running".to_string());
                } else {
                    self.run_export(ex.job, ex.items, true, ctx);
                }
            }
            Redo::Edits(recs) => {
                let (mut msg, reverses, retry) = edit_undo::undo_all(&recs, &SystemTrash, true);
                self.stamp_undo("redo edits", reverses.len(), recs.len());
                for r in &reverses {
                    self.edit_reversed(r.path(), true);
                }
                if !retry.is_empty() {
                    self.history.push_redo(Redo::Edits(retry));
                }
                if !reverses.is_empty() {
                    if let Some(n) = self.history.push_keep_redo(Action::Edits(reverses)) {
                        msg = format!("{msg}  ({n})");
                    }
                }
                self.status = Some(msg);
            }
            Redo::Edit(rec) => match edit_undo::undo(&rec, &SystemTrash, true) {
                Ok((msg, reverse)) => {
                    self.stamp_undo("redo edit", 1, 1);
                    let msg = match edit_undo::save(&reverse) {
                        Ok(()) => msg,
                        Err(e) => format!("{msg}  (u to undo until quit: {e})"),
                    };
                    self.edit_reversed(rec.path(), true);
                    let note = self.history.push_keep_redo(Action::Edit(reverse));
                    self.status = Some(match note {
                        Some(n) => format!("{msg}  ({n})"),
                        None => msg,
                    });
                }
                Err(e) => {
                    self.stamp_undo("redo edit", 0, 1);
                    if rec.still_matches() {
                        self.history.push_redo(Redo::Edit(rec));
                    }
                    self.alert(e);
                }
            },
        }
    }

    /// `--verbose`: `blik: undo edit: 1/1 back` - counts only, no file names.
    fn stamp_undo(&self, what: &str, back: usize, of: usize) {
        if self.verbose {
            println!("blik: {what}: {back}/{of} back");
        }
    }

    fn listed(&self, path: &Path) -> Option<ItemId> {
        let mut items = self.playlist.items().iter();
        let it = items.find(|it| it.source.path() == Some(path))?;
        Some(it.id)
    }

    /// A write to `path` was undone, or done `again`: its turn by the list follows (T-553), its old pixels go.
    fn edit_reversed(&mut self, path: &Path, again: bool) {
        let Some(id) = self.listed(path) else {
            return;
        };
        let now = self.list_turn(id);
        let then = if again {
            self.turns.redone(id, now)
        } else {
            self.turns.undone(id, now)
        };
        if let Some(turn) = then {
            self.set_list_turn(id, turn);
        }
        self.after_disk_edit(id);
    }

    /// What was seen of `id` is in its file now, its list's turn too (T-553).
    fn turn_written(&mut self, id: ItemId) {
        self.turns.written(id, self.list_turn(id));
        self.set_list_turn(id, Orient::IDENTITY);
    }

    fn list_turn(&self, id: ItemId) -> Orient {
        self.playlist
            .get(id)
            .map_or(Orient::IDENTITY, |it| it.source.turn())
    }

    fn set_list_turn(&mut self, id: ItemId, turn: Orient) {
        if let Some(it) = self.playlist.get(id).filter(|it| it.source.turn() != turn) {
            let source = it.source.clone().turned(turn);
            self.playlist.set_source(id, source);
        }
    }

    /// After a successful on-disk edit of image `id`: drop every cache holding the old pixels and
    /// re-center prefetch, so the next frame re-decodes the written file.
    pub(crate) fn after_disk_edit(&mut self, id: ItemId) {
        self.prefetch.forget(id);
        self.thumbs.forget(id);
        self.grid_tex.remove(&id);
        self.grid_shape.edited(id);
        self.grid_names.edited(id);
        self.marked_size.edited(id);
        self.filter_edited(id);
        self.loupe_full = None;
        if self.tex_key.map(|(k, _, _)| k) == Some(id) {
            self.tex = None;
            self.tiles = None;
            self.tex_key = None;
        }
        self.refocus();
    }
}
