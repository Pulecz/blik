//! Cull orchestration: trash / permanent-delete / move / copy over the mutable `Playlist`, plus single-level
//! undo. It acts on the "marked-if-any-else-current" target set (`Playlist::action_targets`) so a single
//! keystroke culls one image or a whole marked batch through the exact same path. It sequences `fileops`
//! (the filesystem primitives) with `Playlist` mutation (auto-advance + auto-unmark) and holds NO toolkit
//! types: the egui bin, `--selftest-cull`, and any future CLI/TUI front-end drive this same code. (It moved
//! from the bin into blik-core in v0.4.1 so it is unit-tested with the rest of the core.) The front-end
//! turns the returned [`Outcome`] into repaints, cache invalidation, and a status line.
//!
//! Safety model (DESIGN R-8): Delete = trash (recoverable, undoable); permanent delete records no undo;
//! move is reversible (move the file back); copy's undo deletes the made copy. Undo NEVER desyncs the list
//! from the disk: an entry whose restore fails is not re-inserted (no phantom entries) and stays in the undo
//! record so `u` retries it; an op that changed nothing leaves the previous undo record intact; and the
//! cursor keeps the SAME image current through a batch cull (only culling the current image advances).

use std::path::{Path, PathBuf};

use crate::{fileops, Item, ItemId, Playlist};

/// One trashed item, enough to restore it: its ORIGINAL list index and the `Item` (whose source is the
/// original path the file is restored to).
pub struct TrashEntry {
    pub idx: usize,
    pub item: Item,
}

/// One moved item: its original list index, the `Item` (original source), and where the file now lives.
pub struct MoveEntry {
    pub idx: usize,
    pub item: Item,
    pub dest: PathBuf,
}

/// The last cull op, for single-level undo. Permanent delete records nothing (not undoable). Each variant
/// holds the whole batch (one item for a plain riffle-cull, many when marks drove it). After a partial undo
/// it holds only the entries that still need restoring.
pub enum CullOp {
    Trashed(Vec<TrashEntry>),
    Moved(Vec<MoveEntry>),
    Copied(Vec<PathBuf>),
}

/// The result of a cull action: a human status line; whether the CURRENT image changed (the front-end then
/// resets the view + re-centers prefetch, else only re-centers); and the ids whose bytes on disk changed
/// identity (an undo restored them), so the front-end forgets any cached decode - or cached failure - for
/// them.
pub struct Outcome {
    pub status: String,
    pub changed: bool,
    pub invalidated_ids: Vec<ItemId>,
}

impl Outcome {
    fn stay(status: impl Into<String>) -> Self {
        Outcome {
            status: status.into(),
            changed: false,
            invalidated_ids: Vec::new(),
        }
    }
    /// `changed` = the current id differs from `before`, so a batch that never touched the current image
    /// does not reset the view the user is looking at.
    fn changed_since(before: Option<ItemId>, pl: &Playlist, status: impl Into<String>) -> Self {
        Outcome {
            status: status.into(),
            changed: pl.current_id() != before,
            invalidated_ids: Vec::new(),
        }
    }
}

/// The directory bound to target `slot` (1..=9), if any.
fn target_dir(targets: &[Option<PathBuf>; 9], slot: u8) -> Option<PathBuf> {
    let idx = (slot as usize).checked_sub(1)?;
    targets.get(idx).cloned().flatten()
}

/// Snapshot `(original index, item, path)` for each target id that is a file source, BEFORE any mutation -
/// so undo can restore exact positions. Skips non-file sources (future URL/bytes variants).
fn plan(pl: &Playlist, ids: &[ItemId]) -> Vec<(usize, Item, PathBuf)> {
    ids.iter()
        .filter_map(|&id| {
            let idx = pl.index_of(id)?;
            let item = pl.get(id)?.clone();
            let path = item.source.path()?.to_path_buf();
            Some((idx, item, path))
        })
        .collect()
}

/// A status line: the file name for a single item, else a count; a failure note carrying the FIRST error
/// (so the user learns why, not just that); and a hint. When nothing succeeded there is no undo hint - the
/// undo record still belongs to the previous op.
fn status(
    verb: &str,
    first_label: Option<&str>,
    n: usize,
    errors: usize,
    first_error: Option<&str>,
    hint: &str,
) -> String {
    let failure = match (errors, first_error) {
        (0, _) => String::new(),
        (_, Some(e)) => format!(" ({errors} failed: {e})"),
        (_, None) => format!(" ({errors} failed)"),
    };
    if n == 0 {
        return format!("nothing {verb}{failure}");
    }
    let subject = match (n, first_label) {
        (1, Some(l)) => l.to_string(),
        _ => format!("{n} images"),
    };
    format!("{verb} {subject}{failure}  ({hint})")
}

/// Trash (or, if `permanent`, permanently delete) the target set, removing each from the list. Culling the
/// current image lets the next slide in (auto-advance); culling marked images elsewhere keeps the current
/// one. Permanent delete is NOT recorded for undo. An op that deleted nothing leaves the previous undo
/// record untouched.
pub fn trash_targets(pl: &mut Playlist, undo: &mut Option<CullOp>, permanent: bool) -> Outcome {
    let ids = pl.action_targets();
    if ids.is_empty() {
        return Outcome::stay("no image");
    }
    let planned = plan(pl, &ids);
    if planned.is_empty() {
        return Outcome::stay("cannot delete: not a file source");
    }
    let before = pl.current_id();
    let mut entries = Vec::new();
    let mut errors = 0;
    let mut first_error: Option<String> = None;
    let mut first_label = None;
    for (idx, item, path) in planned {
        if first_label.is_none() {
            first_label = Some(item.source.label());
        }
        let res = if permanent {
            fileops::permanent_delete(&path)
        } else {
            fileops::trash(&path)
        };
        match res {
            Ok(()) => {
                if let Some(cur) = pl.index_of(item.id) {
                    pl.remove(cur); // also auto-unmarks
                }
                entries.push(TrashEntry { idx, item });
            }
            Err(e) => {
                errors += 1;
                first_error.get_or_insert(e);
            }
        }
    }
    let n = entries.len();
    let (verb, hint) = if permanent {
        ("deleted", "permanent, no undo")
    } else {
        ("trashed", "u to undo")
    };
    let text = status(
        verb,
        first_label.as_deref(),
        n,
        errors,
        first_error.as_deref(),
        hint,
    );
    if n > 0 {
        *undo = if permanent {
            None
        } else {
            Some(CullOp::Trashed(entries))
        };
    }
    Outcome::changed_since(before, pl, text)
}

/// Move (or, if `copy`, copy) the target set into `slot`. Move removes each from the list (the current one
/// auto-advances); copy leaves them in place + keeps the marks (so a selection can be copied into several
/// bins). An op that moved / copied nothing leaves the previous undo record untouched.
pub fn send_targets(
    pl: &mut Playlist,
    targets: &[Option<PathBuf>; 9],
    undo: &mut Option<CullOp>,
    slot: u8,
    copy: bool,
) -> Outcome {
    let Some(dir) = target_dir(targets, slot) else {
        return Outcome::stay(format!(
            "target {slot} not set (bind it under [targets] in config)"
        ));
    };
    let ids = pl.action_targets();
    send_to_dir(
        pl,
        undo,
        &ids,
        &dir,
        copy,
        &format!("slot {slot}, u to undo"),
    )
}

/// Move (or copy) an explicit id set into `dir` - the shared body of the digit keys (`send_targets`
/// resolves the slot) and the tree's drag-and-drop (v0.5: the dropped ids, the row's folder). `hint`
/// ends the status line. Semantics as [`send_targets`].
pub fn send_to_dir(
    pl: &mut Playlist,
    undo: &mut Option<CullOp>,
    ids: &[ItemId],
    dir: &Path,
    copy: bool,
    hint: &str,
) -> Outcome {
    if ids.is_empty() {
        return Outcome::stay("no image");
    }
    let planned = plan(pl, ids);
    if planned.is_empty() {
        return Outcome::stay("cannot move: not a file source");
    }
    if copy {
        let mut made = Vec::new();
        let mut errors = 0;
        let mut first_error: Option<String> = None;
        let mut first_label = None;
        for (_, item, path) in &planned {
            if first_label.is_none() {
                first_label = Some(item.source.label());
            }
            match fileops::copy_into(path, dir) {
                Ok(m) => made.push(m),
                Err(e) => {
                    errors += 1;
                    first_error.get_or_insert(e);
                }
            }
        }
        let n = made.len();
        let text = status(
            "copied",
            first_label.as_deref(),
            n,
            errors,
            first_error.as_deref(),
            hint,
        );
        if n > 0 {
            *undo = Some(CullOp::Copied(made));
        }
        Outcome::stay(text)
    } else {
        let before = pl.current_id();
        let mut entries = Vec::new();
        let mut errors = 0;
        let mut first_error: Option<String> = None;
        let mut first_label = None;
        for (idx, item, path) in planned {
            if first_label.is_none() {
                first_label = Some(item.source.label());
            }
            match fileops::move_into(&path, dir) {
                Ok(dest) => {
                    if let Some(cur) = pl.index_of(item.id) {
                        pl.remove(cur);
                    }
                    entries.push(MoveEntry { idx, item, dest });
                }
                Err(e) => {
                    errors += 1;
                    first_error.get_or_insert(e);
                }
            }
        }
        let n = entries.len();
        let text = status(
            "moved",
            first_label.as_deref(),
            n,
            errors,
            first_error.as_deref(),
            hint,
        );
        if n > 0 {
            *undo = Some(CullOp::Moved(entries));
        }
        Outcome::changed_since(before, pl, text)
    }
}

/// An undo-record entry: its original list index and the item to put back.
trait Restorable {
    fn idx(&self) -> usize;
    fn into_item(self) -> Item;
}

impl Restorable for TrashEntry {
    fn idx(&self) -> usize {
        self.idx
    }
    fn into_item(self) -> Item {
        self.item
    }
}

impl Restorable for MoveEntry {
    fn idx(&self) -> usize {
        self.idx
    }
    fn into_item(self) -> Item {
        self.item
    }
}

/// What a batch restore did: the ids put back (the front-end forgets their cached decodes), the lowest
/// landing index (the cursor goes there, so an undo shows the restored image), the entries that FAILED
/// (kept for a retry), and the first error.
struct Restored<E> {
    ids: Vec<ItemId>,
    lowest_landing: Option<usize>,
    failed: Vec<E>,
    first_error: Option<String>,
}

/// Restore a batch in ASCENDING original-index order so each lands back where it was. An entry whose
/// filesystem restore fails is NOT re-inserted (the list must never name a file that is not there) and is
/// returned for a retry. The failed entries below a restored one are absent from the list, so its landing
/// index is its original index minus their count - that keeps the relative order exact across a partial
/// undo and its later retries.
fn restore_batch<E: Restorable>(
    pl: &mut Playlist,
    mut entries: Vec<E>,
    restore: impl Fn(&E) -> Result<(), String>,
) -> Restored<E> {
    entries.sort_by_key(|e| e.idx());
    let mut out = Restored {
        ids: Vec::new(),
        lowest_landing: None,
        failed: Vec::new(),
        first_error: None,
    };
    for entry in entries {
        match restore(&entry) {
            Ok(()) => {
                let idx = entry.idx().saturating_sub(out.failed.len());
                let item = entry.into_item();
                out.ids.push(item.id);
                let landing = pl.insert(idx, item);
                out.lowest_landing = Some(out.lowest_landing.map_or(landing, |l| l.min(landing)));
            }
            Err(message) => {
                out.first_error.get_or_insert(message);
                out.failed.push(entry);
            }
        }
    }
    if let Some(index) = out.lowest_landing {
        pl.go(index);
    }
    out
}

/// `undo: moved 3 back` / `undo: moved 2 back, 1 failed (u retries): <first error>`.
fn undo_status(
    verb: &str,
    tail: &str,
    done: usize,
    total: usize,
    first_error: Option<&str>,
) -> String {
    let failed = total.saturating_sub(done);
    if failed == 0 {
        format!("undo: {verb} {done} {tail}")
    } else {
        format!(
            "undo: {verb} {done} {tail}, {failed} failed (u retries): {}",
            first_error.unwrap_or("unknown error")
        )
    }
}

/// Reverse the last cull op (single level). Entries whose restore fails stay in the undo record, so pressing
/// `u` again retries just those; the list only ever gains entries whose file is really back.
pub fn undo_last(pl: &mut Playlist, undo: &mut Option<CullOp>) -> Outcome {
    let Some(op) = undo.take() else {
        return Outcome::stay("nothing to undo");
    };
    let before = pl.current_id();
    match op {
        CullOp::Trashed(entries) => {
            let total = entries.len();
            let restored = restore_batch(pl, entries, |e| match e.item.source.path() {
                Some(p) => fileops::untrash(p),
                None => Err("not a file source".to_string()),
            });
            let text = undo_status(
                "restored",
                "from trash",
                restored.ids.len(),
                total,
                restored.first_error.as_deref(),
            );
            if !restored.failed.is_empty() {
                *undo = Some(CullOp::Trashed(restored.failed));
            }
            let mut outcome = Outcome::changed_since(before, pl, text);
            outcome.invalidated_ids = restored.ids;
            outcome
        }
        CullOp::Moved(entries) => {
            let total = entries.len();
            let restored = restore_batch(pl, entries, |e| match e.item.source.path() {
                Some(p) => fileops::move_back(&e.dest, p),
                None => Err("not a file source".to_string()),
            });
            let text = undo_status(
                "moved",
                "back",
                restored.ids.len(),
                total,
                restored.first_error.as_deref(),
            );
            if !restored.failed.is_empty() {
                *undo = Some(CullOp::Moved(restored.failed));
            }
            let mut outcome = Outcome::changed_since(before, pl, text);
            outcome.invalidated_ids = restored.ids;
            outcome
        }
        CullOp::Copied(made) => {
            let total = made.len();
            let mut failed = Vec::new();
            let mut first_error: Option<String> = None;
            for path in made {
                // A copy already gone (deleted by hand meanwhile) counts as undone.
                if !fileops::occupied(&path) {
                    continue;
                }
                if let Err(e) = fileops::permanent_delete(&path) {
                    first_error.get_or_insert(e);
                    failed.push(path);
                }
            }
            let text = undo_status(
                "removed",
                "copies",
                total - failed.len(),
                total,
                first_error.as_deref(),
            );
            if !failed.is_empty() {
                *undo = Some(CullOp::Copied(failed));
            }
            Outcome::stay(text)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;
    use std::path::Path;
    use std::sync::atomic::{AtomicU32, Ordering};

    static COUNTER: AtomicU32 = AtomicU32::new(0);

    /// A unique empty scratch dir under the system temp dir. Removed by the test.
    fn scratch() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("blik-cull-{}-{}", std::process::id(), n));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// An inbox of `n` files `img_0.png ..` as a playlist with the cursor at `start`, plus a bin in slot 1.
    fn setup(n: usize, start: usize) -> (PathBuf, PathBuf, Playlist, [Option<PathBuf>; 9]) {
        let inbox = scratch();
        let bin = scratch();
        let files: Vec<PathBuf> = (0..n).map(|i| inbox.join(format!("img_{i}.png"))).collect();
        for f in &files {
            std::fs::write(f, b"x").unwrap();
        }
        let pl = Playlist::new(files.into_iter().map(Source::File), start);
        let mut targets: [Option<PathBuf>; 9] = std::array::from_fn(|_| None);
        targets[0] = Some(bin.clone());
        (inbox, bin, pl, targets)
    }

    fn ids(pl: &Playlist) -> Vec<ItemId> {
        pl.items().iter().map(|it| it.id).collect()
    }

    fn cleanup(dirs: &[&Path]) {
        for d in dirs {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn move_undo_round_trip_restores_position_and_cursor() {
        let (inbox, bin, mut pl, targets) = setup(4, 1);
        let mut undo = None;
        let o = send_targets(&mut pl, &targets, &mut undo, 1, false);
        assert!(o.changed, "culling the current image advances");
        assert_eq!(ids(&pl), vec![0, 2, 3]);
        assert_eq!(pl.current_id(), Some(2), "the next image slid in");
        assert!(bin.join("img_1.png").exists());
        assert!(matches!(undo, Some(CullOp::Moved(_))));

        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert!(o.changed);
        assert_eq!(o.invalidated_ids, vec![1]);
        assert_eq!(ids(&pl), vec![0, 1, 2, 3]);
        assert_eq!(pl.current_id(), Some(1), "undo shows the restored image");
        assert!(inbox.join("img_1.png").exists());
        assert!(!bin.join("img_1.png").exists());
        assert!(undo.is_none());
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn send_to_dir_moves_an_explicit_id_set_and_undoes() {
        let (inbox, bin, mut pl, _) = setup(4, 0);
        let drop_bin = scratch();
        let mut undo = None;
        // a drop of ids 2 + 3 while the cursor sits on 0: the current image is untouched
        let o = send_to_dir(&mut pl, &mut undo, &[2, 3], &drop_bin, false, "u to undo");
        assert_eq!(o.status, "moved 2 images  (u to undo)");
        assert!(!o.changed);
        assert_eq!(ids(&pl), vec![0, 1]);
        assert!(drop_bin.join("img_2.png").exists() && drop_bin.join("img_3.png").exists());
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 2 back");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3]);
        // a copy leaves the list alone
        let o = send_to_dir(&mut pl, &mut undo, &[1], &drop_bin, true, "u to undo");
        assert_eq!(o.status, "copied img_1.png  (u to undo)");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3]);
        assert!(drop_bin.join("img_1.png").exists() && inbox.join("img_1.png").exists());
        assert_eq!(
            send_to_dir(&mut pl, &mut undo, &[], &drop_bin, false, "").status,
            "no image"
        );
        cleanup(&[&inbox, &bin, &drop_bin]);
    }

    #[test]
    fn batch_move_before_cursor_keeps_current_and_undo_lands_on_lowest() {
        let (inbox, bin, mut pl, targets) = setup(5, 3); // cursor on id 3
        pl.mark_toggle(0);
        pl.mark_toggle(1);
        let mut undo = None;
        let o = send_targets(&mut pl, &targets, &mut undo, 1, false);
        assert!(!o.changed, "the current image was not touched");
        assert_eq!(ids(&pl), vec![2, 3, 4]);
        assert_eq!(pl.current_id(), Some(3));
        assert_eq!(pl.cursor(), 1);
        assert_eq!(pl.marked_count(), 0, "auto-unmarked");

        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 2 back");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3, 4]);
        assert_eq!(pl.cursor(), 0, "cursor lands on the lowest restored item");
        assert!(o.changed);
        assert_eq!(o.invalidated_ids, vec![0, 1]);
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn undo_keeps_failed_entries_for_retry() {
        let (inbox, bin, mut pl, targets) = setup(3, 0);
        let mut undo = None;
        send_targets(&mut pl, &targets, &mut undo, 1, false);
        assert_eq!(ids(&pl), vec![1, 2]);
        // Something else appears at the original path.
        std::fs::write(inbox.join("img_0.png"), b"occupant").unwrap();

        let o = undo_last(&mut pl, &mut undo);
        assert!(
            o.status
                .starts_with("undo: moved 0 back, 1 failed (u retries):"),
            "{}",
            o.status
        );
        assert!(!o.changed);
        assert!(o.invalidated_ids.is_empty());
        assert_eq!(
            ids(&pl),
            vec![1, 2],
            "no phantom entry for the unrestored file"
        );
        assert_eq!(
            std::fs::read(inbox.join("img_0.png")).unwrap(),
            b"occupant",
            "the occupant was not clobbered"
        );
        assert!(
            bin.join("img_0.png").exists(),
            "the moved file stays in the bin"
        );
        assert!(
            matches!(&undo, Some(CullOp::Moved(entries)) if entries.len() == 1),
            "the failed entry is kept for a retry"
        );

        std::fs::remove_file(inbox.join("img_0.png")).unwrap();
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert_eq!(ids(&pl), vec![0, 1, 2]);
        assert_eq!(pl.current_id(), Some(0));
        assert!(undo.is_none());
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn undo_partial_failure_preserves_relative_order() {
        let (inbox, bin, mut pl, targets) = setup(6, 0);
        for id in [2, 3, 4] {
            pl.mark_toggle(id);
        }
        let mut undo = None;
        send_targets(&mut pl, &targets, &mut undo, 1, false);
        assert_eq!(ids(&pl), vec![0, 1, 5]);
        std::fs::write(inbox.join("img_2.png"), b"occupant").unwrap();

        let o = undo_last(&mut pl, &mut undo);
        assert!(o.status.contains("moved 2 back, 1 failed"), "{}", o.status);
        assert_eq!(
            ids(&pl),
            vec![0, 1, 3, 4, 5],
            "3 and 4 land in order, below 5"
        );
        assert_eq!(pl.cursor(), 2, "on the lowest restored (id 3)");
        assert_eq!(o.invalidated_ids, vec![3, 4]);

        std::fs::remove_file(inbox.join("img_2.png")).unwrap();
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert_eq!(ids(&pl), vec![0, 1, 2, 3, 4, 5], "the retry lands exactly");
        assert_eq!(pl.current_id(), Some(2));
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn failed_op_keeps_previous_undo_record() {
        let (inbox, bin, mut pl, targets) = setup(3, 0);
        let mut undo = None;
        send_targets(&mut pl, &targets, &mut undo, 1, false); // id 0 -> bin, undoable
        assert_eq!(pl.current_id(), Some(1));
        // The current file vanishes behind blik's back; the next move can do nothing.
        std::fs::remove_file(inbox.join("img_1.png")).unwrap();
        let o = send_targets(&mut pl, &targets, &mut undo, 1, false);
        assert!(
            o.status.starts_with("nothing moved (1 failed: "),
            "{}",
            o.status
        );
        assert!(!o.changed);
        assert_eq!(ids(&pl), vec![1, 2], "a failed move removes nothing");
        assert!(
            matches!(&undo, Some(CullOp::Moved(entries)) if entries.len() == 1 && entries[0].item.id == 0),
            "the previous undo record survived the failed op"
        );
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: moved 1 back");
        assert_eq!(ids(&pl), vec![0, 1, 2]);
        // Same rule for permanent delete: deleting nothing does not clear the (now empty) undo slot.
        send_targets(&mut pl, &targets, &mut undo, 1, false); // id 0 -> bin again
        assert!(undo.is_some());
        pl.go(0); // current = id 1, whose file is gone
        let o = trash_targets(&mut pl, &mut undo, true);
        assert!(
            o.status.starts_with("nothing deleted (1 failed: "),
            "{}",
            o.status
        );
        assert!(
            undo.is_some(),
            "a no-op permanent delete keeps the undo record"
        );
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn copy_undo_treats_missing_copy_as_done() {
        let (inbox, bin, mut pl, targets) = setup(2, 0);
        let mut undo = None;
        let o = send_targets(&mut pl, &targets, &mut undo, 1, true);
        assert!(!o.changed);
        assert_eq!(ids(&pl), vec![0, 1], "copy leaves the list alone");
        assert!(bin.join("img_0.png").exists());
        std::fs::remove_file(bin.join("img_0.png")).unwrap(); // deleted by hand meanwhile
        let o = undo_last(&mut pl, &mut undo);
        assert_eq!(o.status, "undo: removed 1 copies");
        assert!(undo.is_none());
        cleanup(&[&inbox, &bin]);
    }

    #[test]
    fn status_line_shapes() {
        assert_eq!(
            status("moved", Some("a.png"), 1, 0, None, "slot 1, u to undo"),
            "moved a.png  (slot 1, u to undo)"
        );
        assert_eq!(
            status(
                "moved",
                Some("a.png"),
                3,
                1,
                Some("boom"),
                "slot 1, u to undo"
            ),
            "moved 3 images (1 failed: boom)  (slot 1, u to undo)"
        );
        assert_eq!(
            status(
                "moved",
                Some("a.png"),
                0,
                1,
                Some("boom"),
                "slot 1, u to undo"
            ),
            "nothing moved (1 failed: boom)"
        );
        assert_eq!(
            undo_status("moved", "back", 2, 2, None),
            "undo: moved 2 back"
        );
        assert_eq!(
            undo_status("restored", "from trash", 1, 3, Some("gone")),
            "undo: restored 1 from trash, 2 failed (u retries): gone"
        );
    }
}
