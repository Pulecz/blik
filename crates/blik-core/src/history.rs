//! The undo / redo history (D-061): every cull op and on-disk edit of the session on one stack, newest
//! last, `[undo] depth` deep (default 100). `u` pops the newest; what an undo brought back can be redone
//! (`U`) until a new action happens. After a folder switch the older entries are DETACHED: their undo
//! still puts files back on disk, but never into the other folder's list, and redo starts over.
//!
//! Memory-mode edit records hold whole files in RAM; their sum is capped by `[edit] undo_memory_mb`, the
//! oldest dropped first.

use std::collections::VecDeque;

use crate::cull::{CullOp, CullRedo};
use crate::edit_undo::{memory_bytes, EditUndo};

/// Built-in `[undo] depth`.
pub const DEFAULT_UNDO_DEPTH: usize = 100;

/// One undoable action.
pub enum Action {
    Cull(CullOp),
    Edit(EditUndo),
    /// A bulk write over the marked images (T-046): one step for all of them.
    Edits(Vec<EditUndo>),
    /// A GUI export (alt+s / alt+x, D-070): undo deletes the copies it made, while unchanged.
    Export(crate::batch::Export),
    /// Save a copy as (T-079): undo trashes the copy while unchanged.
    Saved(crate::save::Saved),
    /// A rename from the GUI (T-227, D-281) or a datefolders run (T-338): undo reverses the moves of
    /// the organize log at `log` (`organize::undo`), refusing a file that changed since. `kind` is
    /// the organize command's name, "rename" or "datefolders".
    Renamed {
        log: std::path::PathBuf,
        moves: Vec<crate::organize::Move>,
        kind: &'static str,
    },
}

/// One redoable action: what an undo brought back.
pub enum Redo {
    Cull(CullRedo),
    Edit(EditUndo),
    Edits(Vec<EditUndo>),
    /// Run an undone export again (new files; the old names may be free or get ` (n)`).
    Export(crate::batch::Export),
    /// Bring a saved copy back from the trash (T-079).
    Saved(crate::save::Saved),
    /// Rename again what an undo put back (T-227), with a new log; the organize kind (T-338).
    Renamed(Vec<crate::organize::Move>, &'static str),
}

struct Entry {
    action: Action,
    /// Recorded in the folder that is still shown (cull undo may put items back into the list).
    attached: bool,
}

pub struct History {
    undo: VecDeque<Entry>,
    redo: Vec<Redo>,
    depth: usize,
    memory_budget: u64,
}

impl History {
    pub fn new(depth: usize, memory_budget: u64) -> History {
        History {
            undo: VecDeque::new(),
            redo: Vec::new(),
            depth: depth.max(1),
            memory_budget,
        }
    }

    /// Other limits. What is there already stays until the next action: a smaller number that is only tried and
    /// taken back loses nothing.
    pub fn set_limits(&mut self, depth: usize, memory_budget: u64) {
        (self.depth, self.memory_budget) = (depth.max(1), memory_budget);
    }

    pub fn limits(&self) -> (usize, u64) {
        (self.depth, self.memory_budget)
    }

    /// A new action: on top of the history; it clears redo (a new branch). Returns a note when the
    /// memory budget dropped older memory records.
    pub fn push(&mut self, action: Action) -> Option<String> {
        self.redo.clear();
        self.push_keep_redo(action)
    }

    /// A redone action: back on top, redo kept (the rest of the redo chain stays available).
    pub fn push_keep_redo(&mut self, action: Action) -> Option<String> {
        self.undo.push_back(Entry {
            action,
            attached: true,
        });
        while self.undo.len() > self.depth {
            self.undo.pop_front();
        }
        self.enforce_memory()
    }

    /// Put back an action whose undo failed part-way (retry semantics: `u` again retries it).
    pub fn push_back_failed(&mut self, action: Action, attached: bool) {
        self.undo.push_back(Entry { action, attached });
    }

    /// The newest action and whether it is attached to the shown folder.
    pub fn pop_undo(&mut self) -> Option<(Action, bool)> {
        self.undo.pop_back().map(|e| (e.action, e.attached))
    }

    pub fn push_redo(&mut self, redo: Redo) {
        self.redo.push(redo);
        self.enforce_memory();
    }

    pub fn pop_redo(&mut self) -> Option<Redo> {
        self.redo.pop()
    }

    /// The shown folder changed: every recorded action is detached, and redo starts over.
    pub fn detach_all(&mut self) {
        for e in &mut self.undo {
            e.attached = false;
        }
        self.redo.clear();
    }

    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// Drop the oldest memory records until their sum fits the budget (redo first: it is the older
    /// branch of intent; then the undo stack from the oldest end).
    fn enforce_memory(&mut self) -> Option<String> {
        let mut dropped = 0;
        while self.memory_total() > self.memory_budget {
            if let Some(i) = self.redo.iter().position(|r| redo_memory(r) > 0) {
                self.redo.remove(i);
            } else if let Some(i) = self.undo.iter().position(|e| action_memory(&e.action) > 0) {
                self.undo.remove(i);
            } else {
                break;
            }
            dropped += 1;
        }
        (dropped > 0).then(|| {
            format!("oldest memory undo dropped ({dropped}; [edit] undo_memory_mb is the total)")
        })
    }

    fn memory_total(&self) -> u64 {
        let undo: u64 = self.undo.iter().map(|e| action_memory(&e.action)).sum();
        let redo: u64 = self.redo.iter().map(redo_memory).sum();
        undo + redo
    }
}

fn action_memory(a: &Action) -> u64 {
    match a {
        Action::Edit(r) => memory_bytes(r),
        Action::Edits(rs) => rs.iter().map(memory_bytes).sum(),
        Action::Cull(_) | Action::Export(_) | Action::Saved(_) | Action::Renamed { .. } => 0,
    }
}

fn redo_memory(r: &Redo) -> u64 {
    match r {
        Redo::Edit(e) => memory_bytes(e),
        Redo::Edits(es) => es.iter().map(memory_bytes).sum(),
        Redo::Cull(_) | Redo::Export(_) | Redo::Saved(_) | Redo::Renamed(..) => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit_undo::Stamp;
    use std::path::PathBuf;

    fn mem(n: usize) -> Action {
        let s = Stamp {
            len: 0,
            mtime_s: 0,
            mtime_ns: 0,
        };
        Action::Edit(EditUndo::Memory {
            path: PathBuf::from("/x"),
            real: None,
            original: vec![0; n],
            original_stamp: s,
            edited: s,
        })
    }

    fn copied(n: usize) -> Action {
        Action::Cull(CullOp::Copied {
            made: vec![(
                PathBuf::from(format!("/c{n}")),
                Stamp {
                    len: 0,
                    mtime_s: 0,
                    mtime_ns: 0,
                },
            )],
            sources: Vec::new(),
            dir: PathBuf::from("/d"),
        })
    }

    fn made(a: &Action) -> String {
        match a {
            Action::Cull(CullOp::Copied { made, .. }) => made[0].0.display().to_string(),
            _ => "?".into(),
        }
    }

    #[test]
    fn depth_drops_the_oldest_and_pops_newest_first() {
        let mut h = History::new(3, 0);
        for n in 0..5 {
            h.push(copied(n));
        }
        assert_eq!(h.undo_len(), 3);
        let order: Vec<String> =
            std::iter::from_fn(|| h.pop_undo().map(|(a, _)| made(&a))).collect();
        assert_eq!(order, ["/c4", "/c3", "/c2"]);
    }

    #[test]
    fn a_new_action_clears_redo_a_redone_one_keeps_it() {
        let mut h = History::new(10, 0);
        h.push_redo(Redo::Cull(CullRedo::Trash(Vec::new())));
        h.push_redo(Redo::Cull(CullRedo::Trash(Vec::new())));
        h.push_keep_redo(copied(1));
        assert_eq!(h.redo_len(), 2);
        h.push(copied(2));
        assert_eq!(h.redo_len(), 0);
    }

    #[test]
    fn folder_switch_detaches_and_clears_redo() {
        let mut h = History::new(10, 0);
        h.push(copied(1));
        h.push_redo(Redo::Cull(CullRedo::Trash(Vec::new())));
        h.detach_all();
        assert_eq!(h.redo_len(), 0);
        let (_, attached) = h.pop_undo().unwrap();
        assert!(!attached);
    }

    #[test]
    fn memory_budget_is_a_total_and_drops_the_oldest() {
        let mut h = History::new(10, 100);
        assert!(h.push(mem(60)).is_none());
        h.push(copied(1));
        let note = h.push(mem(60)).expect("over budget");
        assert!(note.contains("undo_memory_mb"), "{note}");
        assert_eq!(
            h.undo_len(),
            2,
            "the older memory record went, the cull op stayed"
        );
        let (newest, _) = h.pop_undo().unwrap();
        assert!(matches!(newest, Action::Edit(_)));
    }

    #[test]
    fn a_bulk_step_counts_all_its_memory_records() {
        let Action::Edit(rec) = mem(40) else {
            unreachable!()
        };
        let mut h = History::new(10, 100);
        assert!(h
            .push(Action::Edits(vec![rec.clone(), rec.clone()]))
            .is_none());
        let note = h.push(mem(40)).expect("80 + 40 is over 100");
        assert!(note.contains("dropped (1;"), "{note}");
        assert_eq!(h.undo_len(), 1, "the whole bulk step went, as one");
        h.push_redo(Redo::Edits(vec![rec.clone(), rec]));
        assert_eq!(
            h.redo_len(),
            0,
            "40 + a redo bulk of 80 is over 100: the redo goes first"
        );
    }
}
