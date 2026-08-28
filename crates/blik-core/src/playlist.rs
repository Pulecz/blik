//! The mutable playlist model (DESIGN.md section 5, "Cull": direct list-model update, no ghosts).
//!
//! v0.1 held the image list as a frozen `Arc<[Source]>` with a positional-index cursor and an index-keyed
//! prefetch cache. Cull (v0.2) removes and moves items, which a positional model cannot express without
//! shifting every later index and staling the cache. So the list becomes a `Playlist` of items each with a
//! STABLE `ItemId`: the id (not the position) is the identity for marks and for the prefetch cache, so a
//! removal in the middle never mis-keys anything.
//!
//! The cull spike (spikes/cull, PASS) validated this shape. This is a fresh rewrite - no spike code is
//! promoted.

use std::collections::HashSet;

use crate::source::Source;

/// A stable, never-reused identity for an item, independent of its current position in the list.
pub type ItemId = u64;

/// One entry in the playlist: its stable id and where its bytes come from.
#[derive(Debug, Clone)]
pub struct Item {
    pub id: ItemId,
    pub source: Source,
}

/// An ordered, mutable list of images with a cursor. Nav moves the cursor; cull removes/inserts items.
/// Ids are handed out monotonically and never reused, so a removed-then-reinserted item keeps its identity.
#[derive(Debug, Clone)]
pub struct Playlist {
    items: Vec<Item>,
    cursor: usize,
    /// Monotonic id source, never reused. Reserved for appended items (a future scan-append / paste); v0.2
    /// only ever RESTORES existing ids (undo re-inserts the same `Item`), so nothing mints from it yet.
    #[allow(dead_code)]
    next_id: ItemId,
    /// Multi-select marks, keyed by stable id (a removal auto-unmarks). In-memory only (persisted / named
    /// bins are the deferred O-5 SQLite feature).
    marks: HashSet<ItemId>,
}

impl Playlist {
    /// Build a playlist from sources in order; the cursor starts at `start` (clamped).
    pub fn new(sources: impl IntoIterator<Item = Source>, start: usize) -> Self {
        let mut next_id: ItemId = 0;
        let items: Vec<Item> = sources
            .into_iter()
            .map(|source| {
                let id = next_id;
                next_id += 1;
                Item { id, source }
            })
            .collect();
        let cursor = if items.is_empty() {
            0
        } else {
            start.min(items.len() - 1)
        };
        Playlist {
            items,
            cursor,
            next_id,
            marks: HashSet::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn len(&self) -> usize {
        self.items.len()
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn items(&self) -> &[Item] {
        &self.items
    }
    pub fn current(&self) -> Option<&Item> {
        self.items.get(self.cursor)
    }
    pub fn current_id(&self) -> Option<ItemId> {
        self.current().map(|it| it.id)
    }
    pub fn get(&self, id: ItemId) -> Option<&Item> {
        self.items.iter().find(|it| it.id == id)
    }
    pub fn index_of(&self, id: ItemId) -> Option<usize> {
        self.items.iter().position(|it| it.id == id)
    }

    // ---- navigation (cursor is clamped, never wraps - matches the v0.1 viewer) ----
    pub fn go(&mut self, i: usize) {
        if !self.items.is_empty() {
            self.cursor = i.min(self.items.len() - 1);
        }
    }
    pub fn next(&mut self) {
        self.go(self.cursor + 1);
    }
    pub fn prev(&mut self) {
        self.go(self.cursor.saturating_sub(1));
    }
    pub fn first(&mut self) {
        self.go(0);
    }
    pub fn last(&mut self) {
        self.go(self.items.len().saturating_sub(1));
    }

    // ---- mutation (cull) ----
    /// Remove the item at `idx`, returning `(idx, item)` for undo. The cursor stays put, so the next item
    /// slides into it (DESIGN's "then advances"); clamped at the end.
    pub fn remove(&mut self, idx: usize) -> Option<(usize, Item)> {
        if idx >= self.items.len() {
            return None;
        }
        let it = self.items.remove(idx);
        self.marks.remove(&it.id); // a culled item is auto-unmarked (no dangling marks)
        if self.cursor >= self.items.len() {
            self.cursor = self.items.len().saturating_sub(1);
        }
        Some((idx, it))
    }

    /// Re-insert an item at `idx` (undo of a remove). The cursor lands on the restored item.
    pub fn insert(&mut self, idx: usize, item: Item) {
        let idx = idx.min(self.items.len());
        self.items.insert(idx, item);
        self.cursor = idx;
    }

    /// Update an item's source in place (e.g. a move changed its path). No-op if the id is gone.
    pub fn set_source(&mut self, id: ItemId, source: Source) {
        if let Some(it) = self.items.iter_mut().find(|it| it.id == id) {
            it.source = source;
        }
    }

    // ---- marks / multi-select (in-memory; a removal auto-unmarks) ----
    /// Toggle the mark on `id`.
    pub fn mark_toggle(&mut self, id: ItemId) {
        if !self.marks.remove(&id) {
            self.marks.insert(id);
        }
    }
    /// Whether `id` is marked.
    pub fn is_marked(&self, id: ItemId) -> bool {
        self.marks.contains(&id)
    }
    /// How many items are marked.
    pub fn marked_count(&self) -> usize {
        self.marks.len()
    }
    /// Clear all marks.
    pub fn clear_marks(&mut self) {
        self.marks.clear();
    }

    /// The ids a cull op should act on: all MARKED ids in list order if any are marked, else just the
    /// current id (the "marked-if-any-else-current" rule). Empty only when the list is empty.
    pub fn action_targets(&self) -> Vec<ItemId> {
        if self.marks.is_empty() {
            self.current_id().into_iter().collect()
        } else {
            self.items
                .iter()
                .filter(|it| self.marks.contains(&it.id))
                .map(|it| it.id)
                .collect()
        }
    }

    /// The ids to prefetch around the cursor, nearest-first within `radius` (center, +1, -1, +2, -2, ...).
    pub fn window_ids(&self, radius: usize) -> Vec<ItemId> {
        let mut out = Vec::with_capacity(radius * 2 + 1);
        if let Some(cur) = self.items.get(self.cursor) {
            out.push(cur.id);
        }
        for d in 1..=radius {
            if let Some(it) = self.items.get(self.cursor + d) {
                out.push(it.id);
            }
            if d <= self.cursor {
                if let Some(it) = self.items.get(self.cursor - d) {
                    out.push(it.id);
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn pl(n: usize, start: usize) -> Playlist {
        Playlist::new(
            (0..n).map(|i| Source::File(PathBuf::from(format!("img_{i}.png")))),
            start,
        )
    }

    #[test]
    fn ids_are_stable_and_distinct() {
        let p = pl(4, 0);
        let ids: Vec<_> = p.items().iter().map(|it| it.id).collect();
        assert_eq!(ids, vec![0, 1, 2, 3]);
    }

    #[test]
    fn nav_clamps_no_wrap() {
        let mut p = pl(3, 0);
        p.prev();
        assert_eq!(p.cursor(), 0);
        p.last();
        assert_eq!(p.cursor(), 2);
        p.next();
        assert_eq!(p.cursor(), 2);
    }

    #[test]
    fn remove_auto_advances_and_keeps_ids() {
        let mut p = pl(4, 1); // cursor on id 1
        let (idx, item) = p.remove(1).unwrap();
        assert_eq!(idx, 1);
        assert_eq!(item.id, 1);
        // cursor stays at index 1, now holding the old id 2 (auto-advance)
        assert_eq!(p.current_id(), Some(2));
        assert_eq!(p.len(), 3);
        // remaining ids keep their identity (0,2,3) - NOT renumbered
        assert_eq!(
            p.items().iter().map(|it| it.id).collect::<Vec<_>>(),
            vec![0, 2, 3]
        );
    }

    #[test]
    fn remove_at_end_clamps_cursor() {
        let mut p = pl(3, 2);
        p.remove(2).unwrap();
        assert_eq!(p.cursor(), 1);
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn insert_restores_and_points_cursor() {
        let mut p = pl(3, 0);
        let (idx, item) = p.remove(1).unwrap();
        p.insert(idx, item);
        assert_eq!(p.cursor(), 1);
        assert_eq!(p.current_id(), Some(1));
        assert_eq!(
            p.items().iter().map(|it| it.id).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    #[test]
    fn window_ids_nearest_first() {
        let p = pl(5, 2);
        assert_eq!(p.window_ids(2), vec![2, 3, 1, 4, 0]);
        let p0 = pl(5, 0);
        assert_eq!(p0.window_ids(2), vec![0, 1, 2]);
    }

    #[test]
    fn mark_toggle_and_auto_unmark_on_remove() {
        let mut p = pl(4, 0);
        p.mark_toggle(1);
        p.mark_toggle(2);
        assert!(p.is_marked(1) && p.is_marked(2));
        assert_eq!(p.marked_count(), 2);
        p.mark_toggle(1); // toggle back off
        assert!(!p.is_marked(1));
        assert_eq!(p.marked_count(), 1);
        // removing a marked item auto-unmarks it (no dangling marks)
        let idx = p.index_of(2).unwrap();
        p.remove(idx);
        assert!(!p.is_marked(2));
        assert_eq!(p.marked_count(), 0);
    }

    #[test]
    fn action_targets_marked_else_current() {
        let mut p = pl(5, 3); // cursor on id 3
        assert_eq!(p.action_targets(), vec![3], "no marks -> the current id");
        p.mark_toggle(4);
        p.mark_toggle(1);
        assert_eq!(
            p.action_targets(),
            vec![1, 4],
            "marked ids come back in list order"
        );
        p.clear_marks();
        assert_eq!(p.action_targets(), vec![3], "cleared -> back to current");
    }

    #[test]
    fn empty_playlist_is_safe() {
        let mut p = Playlist::new(std::iter::empty(), 0);
        assert!(p.is_empty());
        assert_eq!(p.current_id(), None);
        p.next();
        p.remove(0);
        assert_eq!(p.cursor(), 0);
    }
}
