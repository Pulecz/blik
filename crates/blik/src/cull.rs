//! Cull orchestration for the blik bin: trash / permanent-delete / move / copy over the mutable `Playlist`,
//! plus single-level undo. It sequences `blik-core::fileops` (the filesystem primitives) with `Playlist`
//! mutation (auto-advance) but holds NO egui types, so `--selftest-cull` can drive the exact same code
//! headlessly. The App layer turns these into repaints + a status line.
//!
//! Safety model (DESIGN R-8): Delete = trash (recoverable, undoable); permanent delete records no undo;
//! move is reversible (move the file back); copy's undo deletes the made copy.

use std::path::PathBuf;

use blik_core::{fileops, Item, Playlist};

/// One trashed item, enough to restore it: its former list index and the `Item` (whose source is the
/// original path the file is restored to).
pub struct TrashEntry {
    pub idx: usize,
    pub item: Item,
}

/// One moved item: its former list index, the `Item` (original source), and where the file now lives.
pub struct MoveEntry {
    pub idx: usize,
    pub item: Item,
    pub dest: PathBuf,
}

/// The last cull op, for single-level undo. Permanent delete records nothing (not undoable).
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

/// Trash (or, if `permanent`, permanently delete) the current image, removing it from the list so the next
/// image slides in (auto-advance). Permanent delete is NOT recorded for undo.
pub fn trash_current(pl: &mut Playlist, undo: &mut Option<CullOp>, permanent: bool) -> Outcome {
    let idx = pl.cursor();
    let Some(item) = pl.current().cloned() else {
        return Outcome::stay("no image");
    };
    let Some(path) = item.source.path().map(|p| p.to_path_buf()) else {
        return Outcome::stay("cannot delete: not a file source");
    };
    let label = item.source.label();
    let res = if permanent {
        fileops::permanent_delete(&path)
    } else {
        fileops::trash(&path)
    };
    match res {
        Ok(()) => {
            pl.remove(idx);
            if permanent {
                *undo = None;
                Outcome::advance(format!("deleted {label} (permanent, no undo)"))
            } else {
                *undo = Some(CullOp::Trashed(vec![TrashEntry { idx, item }]));
                Outcome::advance(format!("trashed {label}  (u to undo)"))
            }
        }
        Err(e) => Outcome::stay(e),
    }
}

/// Move (or, if `copy`, copy) the current image into target `slot`. Move removes it from the list
/// (auto-advance); copy leaves it in place (so it can be copied into several bins).
pub fn send_current(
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
    let idx = pl.cursor();
    let Some(item) = pl.current().cloned() else {
        return Outcome::stay("no image");
    };
    let Some(path) = item.source.path().map(|p| p.to_path_buf()) else {
        return Outcome::stay("cannot move: not a file source");
    };
    let label = item.source.label();
    if copy {
        match fileops::copy_into(&path, &dir) {
            Ok(made) => {
                *undo = Some(CullOp::Copied(vec![made]));
                Outcome::stay(format!("copied {label} -> slot {slot}  (u to undo)"))
            }
            Err(e) => Outcome::stay(e),
        }
    } else {
        match fileops::move_into(&path, &dir) {
            Ok(dest) => {
                pl.remove(idx);
                *undo = Some(CullOp::Moved(vec![MoveEntry { idx, item, dest }]));
                Outcome::advance(format!("moved {label} -> slot {slot}  (u to undo)"))
            }
            Err(e) => Outcome::stay(e),
        }
    }
}

/// Reverse the last cull op (single level). Entries are restored in reverse index order so a batch lands
/// back in its original positions.
pub fn undo_last(pl: &mut Playlist, undo: &mut Option<CullOp>) -> Outcome {
    let Some(op) = undo.take() else {
        return Outcome::stay("nothing to undo");
    };
    match op {
        CullOp::Trashed(entries) => {
            let mut err = None;
            for e in entries.into_iter().rev() {
                if let Some(p) = e.item.source.path() {
                    if let Err(m) = fileops::untrash(p) {
                        err = Some(m);
                    }
                }
                pl.insert(e.idx, e.item);
            }
            match err {
                Some(m) => Outcome::advance(format!("undo restored from trash (with error: {m})")),
                None => Outcome::advance("undo: restored from trash"),
            }
        }
        CullOp::Moved(entries) => {
            let mut err = None;
            for e in entries.into_iter().rev() {
                if let Some(orig) = e.item.source.path() {
                    if let Err(m) = fileops::move_back(&e.dest, orig) {
                        err = Some(m);
                    }
                }
                pl.insert(e.idx, e.item);
            }
            match err {
                Some(m) => Outcome::advance(format!("undo moved back (with error: {m})")),
                None => Outcome::advance("undo: moved back"),
            }
        }
        CullOp::Copied(made) => {
            for m in made {
                let _ = fileops::permanent_delete(&m);
            }
            Outcome::stay("undo: removed copies")
        }
    }
}
