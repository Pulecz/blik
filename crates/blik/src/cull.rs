//! Cull orchestration for the blik bin: trash / permanent-delete / move / copy over the mutable `Playlist`,
//! plus single-level undo. It acts on the "marked-if-any-else-current" target set (`Playlist::action_targets`)
//! so a single keystroke culls one image or a whole marked batch through the exact same path. It sequences
//! `blik-core::fileops` (the filesystem primitives) with `Playlist` mutation (auto-advance + auto-unmark) but
//! holds NO egui types, so `--selftest-cull` drives the same code headlessly. The App layer turns the
//! returned [`Outcome`] into repaints + a status line.
//!
//! Safety model (DESIGN R-8): Delete = trash (recoverable, undoable); permanent delete records no undo;
//! move is reversible (move the file back); copy's undo deletes the made copy.

use std::path::PathBuf;

use blik_core::{fileops, Item, ItemId, Playlist};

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
/// holds the whole batch (one item for a plain riffle-cull, many when marks drove it).
pub enum CullOp {
    Trashed(Vec<TrashEntry>),
    Moved(Vec<MoveEntry>),
    Copied(Vec<PathBuf>),
}

/// The result of a cull action: a human status line, and whether the current image changed (so the caller
/// resets the view + re-centers prefetch).
pub struct Outcome {
    pub status: String,
    pub changed: bool,
}

impl Outcome {
    fn stay(status: impl Into<String>) -> Self {
        Outcome {
            status: status.into(),
            changed: false,
        }
    }
    fn advance(status: impl Into<String>) -> Self {
        Outcome {
            status: status.into(),
            changed: true,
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

/// A status line: the file name for a single item, else a count; plus a failure note and a hint.
fn status(verb: &str, first_label: Option<&str>, n: usize, errors: usize, hint: &str) -> String {
    let subject = match (n, first_label) {
        (1, Some(l)) => l.to_string(),
        _ => format!("{n} images"),
    };
    let err = if errors > 0 {
        format!(" ({errors} failed)")
    } else {
        String::new()
    };
    format!("{verb} {subject}{err}  ({hint})")
}

/// Trash (or, if `permanent`, permanently delete) the target set, removing each from the list so the next
/// image slides in (auto-advance). Permanent delete is NOT recorded for undo.
pub fn trash_targets(pl: &mut Playlist, undo: &mut Option<CullOp>, permanent: bool) -> Outcome {
    let ids = pl.action_targets();
    if ids.is_empty() {
        return Outcome::stay("no image");
    }
    let planned = plan(pl, &ids);
    if planned.is_empty() {
        return Outcome::stay("cannot delete: not a file source");
    }
    let mut entries = Vec::new();
    let mut errors = 0;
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
            Err(_) => errors += 1,
        }
    }
    let n = entries.len();
    let label = first_label.as_deref();
    if permanent {
        *undo = None;
        Outcome::advance(status("deleted", label, n, errors, "permanent, no undo"))
    } else {
        *undo = Some(CullOp::Trashed(entries));
        Outcome::advance(status("trashed", label, n, errors, "u to undo"))
    }
}

/// Move (or, if `copy`, copy) the target set into `slot`. Move removes each from the list (auto-advance);
/// copy leaves them in place + keeps the marks (so a selection can be copied into several bins).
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
    if ids.is_empty() {
        return Outcome::stay("no image");
    }
    let planned = plan(pl, &ids);
    if planned.is_empty() {
        return Outcome::stay("cannot move: not a file source");
    }
    if copy {
        let mut made = Vec::new();
        let mut errors = 0;
        let mut first_label = None;
        for (_, item, path) in &planned {
            if first_label.is_none() {
                first_label = Some(item.source.label());
            }
            match fileops::copy_into(path, &dir) {
                Ok(m) => made.push(m),
                Err(_) => errors += 1,
            }
        }
        let n = made.len();
        *undo = Some(CullOp::Copied(made));
        Outcome::stay(status(
            "copied",
            first_label.as_deref(),
            n,
            errors,
            &format!("slot {slot}, u to undo"),
        ))
    } else {
        let mut entries = Vec::new();
        let mut errors = 0;
        let mut first_label = None;
        for (idx, item, path) in planned {
            if first_label.is_none() {
                first_label = Some(item.source.label());
            }
            match fileops::move_into(&path, &dir) {
                Ok(dest) => {
                    if let Some(cur) = pl.index_of(item.id) {
                        pl.remove(cur);
                    }
                    entries.push(MoveEntry { idx, item, dest });
                }
                Err(_) => errors += 1,
            }
        }
        let n = entries.len();
        *undo = Some(CullOp::Moved(entries));
        Outcome::advance(status(
            "moved",
            first_label.as_deref(),
            n,
            errors,
            &format!("slot {slot}, u to undo"),
        ))
    }
}

/// Reverse the last cull op (single level). Entries are restored in ASCENDING index order so a batch lands
/// back in its original positions (each insert lands correctly once all lower indices are back).
pub fn undo_last(pl: &mut Playlist, undo: &mut Option<CullOp>) -> Outcome {
    let Some(op) = undo.take() else {
        return Outcome::stay("nothing to undo");
    };
    match op {
        CullOp::Trashed(mut entries) => {
            entries.sort_by_key(|e| e.idx);
            let mut err = None;
            let n = entries.len();
            for e in entries {
                if let Some(p) = e.item.source.path() {
                    if let Err(m) = fileops::untrash(p) {
                        err = Some(m);
                    }
                }
                pl.insert(e.idx, e.item);
            }
            match err {
                Some(m) => Outcome::advance(format!("undo restored {n} from trash (error: {m})")),
                None => Outcome::advance(format!("undo: restored {n} from trash")),
            }
        }
        CullOp::Moved(mut entries) => {
            entries.sort_by_key(|e| e.idx);
            let mut err = None;
            let n = entries.len();
            for e in entries {
                if let Some(orig) = e.item.source.path() {
                    if let Err(m) = fileops::move_back(&e.dest, orig) {
                        err = Some(m);
                    }
                }
                pl.insert(e.idx, e.item);
            }
            match err {
                Some(m) => Outcome::advance(format!("undo moved {n} back (error: {m})")),
                None => Outcome::advance(format!("undo: moved {n} back")),
            }
        }
        CullOp::Copied(made) => {
            let n = made.len();
            for m in made {
                let _ = fileops::permanent_delete(&m);
            }
            Outcome::stay(format!("undo: removed {n} copies"))
        }
    }
}
