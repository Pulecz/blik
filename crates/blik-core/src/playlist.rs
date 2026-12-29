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

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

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
    /// Monotonic id source, never reused: [`replace`](Self::replace) mints the next folder's items from
    /// it, so an id-keyed cache (prefetch, thumbs, textures) can never mistake an old entry for a new one.
    next_id: ItemId,
    /// Multi-select marks, keyed by stable id (a removal auto-unmarks). In-memory only (persisted / named
    /// bins are the deferred O-5 SQLite feature).
    marks: HashSet<ItemId>,
    /// The item marked last (T-329): a range mark starts there. Kept only while it is marked and in
    /// the list; otherwise the range starts at the marked item nearest the cursor.
    anchor: Option<ItemId>,
    /// How many times [`replace`](Self::replace) swapped the list: the folder watch (T-326)
    /// follows the list it started on and stops when another one comes, by any path.
    generation: u64,
    /// One more at every change of which items the list holds or of their order.
    changes: u64,
    /// One more at every change of a mark.
    mark_changes: u64,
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
            anchor: None,
            generation: 0,
            changes: 0,
            mark_changes: 0,
        }
    }

    /// The list's generation: one more at each [`replace`](Self::replace).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// A number that differs whenever the marked items do (T-514): the marks set or taken, or the list changed.
    pub fn marked_changes(&self) -> u64 {
        self.changes + self.mark_changes
    }

    /// A number that differs whenever the items or their order do (T-513), so what is worked out from the
    /// whole list is worked out once.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Swap in a new list (a folder change from the tree, v0.5): fresh ids continue from `next_id` (never
    /// back to 0), the cursor starts at `start` (clamped), marks are cleared - they named the old items.
    /// The caller drops its id-keyed caches and undo record (a restore into a different list would desync
    /// it, R-8) and re-centres prefetch.
    pub fn replace(&mut self, sources: impl IntoIterator<Item = Source>, start: usize) {
        self.changes += 1;
        self.generation += 1;
        let mut next_id = self.next_id;
        self.items = sources
            .into_iter()
            .map(|source| {
                let id = next_id;
                next_id += 1;
                Item { id, source }
            })
            .collect();
        self.next_id = next_id;
        self.cursor = if self.items.is_empty() {
            0
        } else {
            start.min(self.items.len() - 1)
        };
        self.marks.clear();
        self.anchor = None;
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

    /// The items `ids` name with their places, in the order of `ids`; one that is not in the list is left out. One walk
    /// over the list, however many are asked for: never [`get`](Self::get) for each of many (T-623).
    pub fn those(&self, ids: &[ItemId]) -> Vec<(usize, &Item)> {
        if let [id] = ids {
            let i = self.index_of(*id);
            return i.map(|i| (i, &self.items[i])).into_iter().collect();
        }
        let wanted: HashSet<ItemId> = ids.iter().copied().collect();
        let items = self.items.iter().enumerate();
        let found: HashMap<ItemId, usize> = items
            .filter(|(_, it)| wanted.contains(&it.id))
            .map(|(i, it)| (it.id, i))
            .collect();
        ids.iter()
            .filter_map(|id| found.get(id).map(|&i| (i, &self.items[i])))
            .collect()
    }

    /// The files of `ids`, in their order, without what is no file on a disk.
    pub fn files_of(&self, ids: &[ItemId]) -> Vec<PathBuf> {
        let those = self.those(ids).into_iter();
        those
            .filter_map(|(_, it)| it.source.path().map(Path::to_path_buf))
            .collect()
    }

    /// The items whose files `paths` name, each with its path; a file the list holds twice is there twice. One walk over
    /// the list.
    pub fn with_files<'a>(
        &self,
        paths: impl IntoIterator<Item = &'a Path>,
    ) -> Vec<(&'a Path, ItemId)> {
        let paths: HashSet<&Path> = paths.into_iter().collect();
        let items = self.items.iter();
        items
            .filter_map(|it| Some((*paths.get(it.source.path()?)?, it.id)))
            .collect()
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

    /// Put the items in the order `ids` names (T-164's sort by sharpness and back). Ids and marks stay;
    /// the cursor stays on the picture it was on. An id not in the list is skipped; an item `ids`
    /// leaves out keeps its place after the named ones, in the list's order (a picture that arrived
    /// while the order was being made).
    pub fn reorder(&mut self, ids: &[ItemId]) {
        self.changes += 1;
        let shown = self.current_id();
        let mut rest: Vec<Option<Item>> = std::mem::take(&mut self.items)
            .into_iter()
            .map(Some)
            .collect();
        let at: HashMap<ItemId, usize> = rest
            .iter()
            .enumerate()
            .filter_map(|(i, it)| it.as_ref().map(|it| (it.id, i)))
            .collect();
        let mut items = Vec::with_capacity(rest.len());
        for id in ids {
            if let Some(it) = at.get(id).and_then(|&i| rest[i].take()) {
                items.push(it);
            }
        }
        items.extend(rest.into_iter().flatten());
        self.items = items;
        if let Some(i) = shown.and_then(|id| self.index_of(id)) {
            self.cursor = i;
        }
    }

    // ---- mutation (cull) ----
    /// Remove the item at `idx`, returning `(idx, item)` for undo. The SAME image stays current: a removal
    /// BEFORE the cursor shifts the cursor down with it (a batch cull of marked images must never change
    /// what you are looking at); a removal AT the cursor lets the next item slide in (DESIGN's "then
    /// advances"); clamped at the end.
    pub fn remove(&mut self, idx: usize) -> Option<(usize, Item)> {
        self.changes += 1;
        if idx >= self.items.len() {
            return None;
        }
        let it = self.items.remove(idx);
        self.marks.remove(&it.id); // a culled item is auto-unmarked (no dangling marks)
        if idx < self.cursor {
            self.cursor -= 1;
        }
        if self.cursor >= self.items.len() {
            self.cursor = self.items.len().saturating_sub(1);
        }
        Some((idx, it))
    }

    /// Re-insert an item at `idx` (clamped to the end; undo of a remove), returning where it landed. The SAME
    /// image stays current: an insert at or before the cursor shifts the cursor up with it. A caller that
    /// wants to SHOW the restored item calls [`go`](Self::go) with the landing index.
    pub fn insert(&mut self, idx: usize, item: Item) -> usize {
        self.changes += 1;
        let had_items = !self.items.is_empty();
        let landing = idx.min(self.items.len());
        self.items.insert(landing, item);
        if had_items && landing <= self.cursor {
            self.cursor += 1;
        }
        landing
    }

    /// Insert a NEW image (a fresh id) at `idx` (clamped to the end) and show it; returns its id. Used
    /// for a file blik itself made next to the current one (the `[open_with]` edit copy, T-021).
    pub fn insert_new(&mut self, idx: usize, source: Source) -> ItemId {
        self.changes += 1;
        let id = self.next_id;
        self.next_id += 1;
        let landing = self.insert(idx, Item { id, source });
        self.go(landing);
        id
    }

    /// Insert a NEW image (a fresh id) at `idx` (clamped to the end) without showing it; the shown
    /// image stays (on an empty list the new one is shown). Used by the folder watch (T-326).
    pub fn insert_fresh(&mut self, idx: usize, source: Source) -> ItemId {
        self.changes += 1;
        let id = self.next_id;
        self.next_id += 1;
        self.insert(idx, Item { id, source });
        id
    }

    /// Many items at once, each before the item that has its place now, or at the end; `new` holds them in the order of
    /// those places. The shown image stays. Returns the first of their new places.
    fn weave(&mut self, new: Vec<(usize, Item)>) -> Option<usize> {
        self.changes += 1;
        let (shown, had_items) = (self.cursor, !self.items.is_empty());
        let mut woven = Vec::with_capacity(self.items.len() + new.len());
        let mut old = std::mem::take(&mut self.items).into_iter();
        let (mut first, mut taken) = (None, 0);
        for (at, item) in new {
            if at > taken {
                woven.extend(old.by_ref().take(at - taken));
                taken = at;
            }
            if had_items && at <= shown {
                self.cursor += 1;
            }
            first = first.or(Some(woven.len()));
            woven.push(item);
        }
        woven.extend(old);
        self.items = woven;
        first
    }

    /// Put many items back, each at the place it had while the ones before it in `back` were in the list too (undo of
    /// a removal): what [`insert`](Self::insert) does one after the other, in one walk. `back` is ordered by place. The
    /// shown image stays; the place of the first that came back is returned.
    pub fn insert_all(&mut self, back: Vec<(usize, Item)>) -> Option<usize> {
        let places = back.into_iter().enumerate();
        // the ones put back before it took a place each
        self.weave(places.map(|(n, (at, it))| (at - n.min(at), it)).collect())
    }

    /// Insert NEW images (fresh ids) without showing them, each before the item that has its place now; `new` is ordered
    /// by place. The shown image stays. Returns their ids. Used by the folder watch (T-326).
    pub fn insert_fresh_all(&mut self, new: Vec<(usize, Source)>) -> Vec<ItemId> {
        let ids: Vec<ItemId> = (self.next_id..).take(new.len()).collect();
        self.next_id += ids.len() as ItemId;
        let new = ids.iter().zip(new);
        self.weave(
            new.map(|(&id, (at, source))| (at, Item { id, source }))
                .collect(),
        );
        ids
    }

    /// Append NEW images at the end (fresh ids). The shown image stays; on an empty list the cursor
    /// (0) lands on the first of them. Used by IPC `loadlist ... append` / `loadfile ... append` (T-063).
    pub fn append(&mut self, sources: impl IntoIterator<Item = Source>) {
        self.changes += 1;
        for source in sources {
            let id = self.next_id;
            self.next_id += 1;
            self.items.push(Item { id, source });
        }
    }

    /// Update an item's source in place (e.g. a move changed its path). No-op if the id is gone. Contract
    /// for callers: the id-keyed decode caches do not see this - `forget(id)` on them, then `set_want`, or a
    /// stale (or stale-FAILED) decode stays attached to the id.
    pub fn set_source(&mut self, id: ItemId, source: Source) {
        self.changes += 1;
        if let Some(it) = self.items.iter_mut().find(|it| it.id == id) {
            it.source = source;
        }
    }

    /// [`set_source`](Self::set_source) for many, in one walk over the list.
    pub fn set_sources(&mut self, mut sources: HashMap<ItemId, Source>) {
        self.changes += 1;
        for it in &mut self.items {
            if let Some(source) = sources.remove(&it.id) {
                it.source = source;
            }
        }
    }

    /// The files of these ids are there now, shown as before, all at once: of two names that were swapped, each is the
    /// other's new one. The caller's part is the one of [`Self::set_source`].
    pub fn set_files(&mut self, mut to: HashMap<ItemId, PathBuf>) {
        self.changes += 1;
        for it in &mut self.items {
            if let Some(to) = to.remove(&it.id) {
                it.source = it.source.moved(to);
            }
        }
    }

    /// Take the items `hide` names out of the list (a filter hides them, T-200, D-279), each with
    /// whether it was marked, in list order. The shown item stays shown when it stays; when it
    /// leaves, the next item that stays takes its place (the last one at the end).
    pub fn set_aside(&mut self, hide: &HashSet<ItemId>) -> Vec<(Item, bool)> {
        self.changes += 1;
        let shown = self.current_id();
        let cursor = self.cursor;
        let mut kept = Vec::with_capacity(self.items.len());
        let mut aside = Vec::new();
        let mut kept_before_cursor = 0;
        for (i, it) in std::mem::take(&mut self.items).into_iter().enumerate() {
            if hide.contains(&it.id) {
                let marked = self.marks.remove(&it.id);
                aside.push((it, marked));
            } else {
                if i < cursor {
                    kept_before_cursor += 1;
                }
                kept.push(it);
            }
        }
        self.items = kept;
        self.cursor = match shown.and_then(|id| self.index_of(id)) {
            Some(i) => i,
            None => kept_before_cursor.min(self.items.len().saturating_sub(1)),
        };
        aside
    }

    /// Put items set aside back at the end, with their marks; the shown item stays. The caller
    /// orders the list after (`reorder`).
    pub fn put_back(&mut self, items: Vec<(Item, bool)>) {
        self.changes += 1;
        for (it, marked) in items {
            if marked {
                self.marks.insert(it.id);
            }
            self.items.push(it);
        }
    }

    // ---- marks / multi-select (in-memory; a removal auto-unmarks) ----
    /// Toggle the mark on `id`.
    pub fn mark_toggle(&mut self, id: ItemId) {
        self.mark_changes += 1;
        if !self.marks.remove(&id) {
            self.marks.insert(id);
            self.anchor = Some(id);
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
        self.mark_changes += 1;
        self.marks.clear();
        self.anchor = None;
    }

    /// Where a range mark starts (T-329): the item marked last while it is still marked and in the
    /// list, else the marked item nearest the cursor (the earlier one on a tie); `None` with no
    /// marked item in the list.
    pub fn mark_anchor(&self) -> Option<usize> {
        if let Some(i) = self
            .anchor
            .filter(|id| self.marks.contains(id))
            .and_then(|id| self.index_of(id))
        {
            return Some(i);
        }
        self.items
            .iter()
            .enumerate()
            .filter(|(_, it)| self.marks.contains(&it.id))
            .min_by_key(|(i, _)| (i.abs_diff(self.cursor), *i))
            .map(|(i, _)| i)
    }

    /// Mark every item from the range's start ([`mark_anchor`](Self::mark_anchor)) to the cursor,
    /// both ends included, either way; the cursor's item becomes the next range's start. Returns how
    /// many items it newly marked, `None` when no item of the list is marked.
    pub fn mark_range(&mut self) -> Option<usize> {
        self.mark_range_of(|_| true)
    }

    /// The same for the items that `shows` tells are seen: the rest of a folded burst keeps its marks (T-463).
    pub fn mark_range_of(&mut self, shows: impl Fn(usize) -> bool) -> Option<usize> {
        self.mark_changes += 1;
        let from = self.mark_anchor()?;
        let to = self.cursor.min(self.items.len().checked_sub(1)?);
        let (lo, hi) = (from.min(to), from.max(to));
        let mut added = 0;
        for (i, it) in self.items.iter().enumerate().take(hi + 1).skip(lo) {
            if shows(i) && self.marks.insert(it.id) {
                added += 1;
            }
        }
        self.anchor = Some(self.items[to].id);
        Some(added)
    }

    /// Flip the mark of every item in the list (T-329). Items set aside by a filter are not in the
    /// list, so they keep theirs. No range start survives: the next range starts nearest the cursor.
    pub fn invert_marks(&mut self) {
        self.invert_marks_of(|_| true);
    }

    /// The same for the items at the places `which` tells.
    pub fn invert_marks_of(&mut self, which: impl Fn(usize) -> bool) {
        self.mark_changes += 1;
        for (_, it) in self.items.iter().enumerate().filter(|(i, _)| which(*i)) {
            if !self.marks.remove(&it.id) {
                self.marks.insert(it.id);
            }
        }
        self.anchor = None;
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

    fn pl(n: usize, start: usize) -> Playlist {
        Playlist::new(
            (0..n).map(|i| Source::File(PathBuf::from(format!("img_{i}.png")))),
            start,
        )
    }

    #[test]
    fn insert_new_mints_a_fresh_id_and_shows_it() {
        let mut p = pl(3, 1);
        let id = p.insert_new(2, Source::File(PathBuf::from("img_1 (edit).png")));
        assert_eq!(id, 3, "ids continue, never reused");
        assert_eq!((p.len(), p.cursor(), p.current_id()), (4, 2, Some(3)));
    }

    #[test]
    fn append_keeps_the_shown_image_and_mints_fresh_ids() {
        let mut p = pl(3, 1);
        p.append((0..2).map(|i| Source::File(PathBuf::from(format!("more_{i}.png")))));
        assert_eq!((p.len(), p.cursor(), p.current_id()), (5, 1, Some(1)));
        assert_eq!(p.items()[4].id, 4);
        let mut e = Playlist::new(Vec::<Source>::new(), 0);
        e.append([Source::File(PathBuf::from("a.png"))]);
        assert_eq!((e.len(), e.cursor(), e.current_id()), (1, 0, Some(0)));
    }

    #[test]
    fn ids_are_stable_and_distinct() {
        let p = pl(4, 0);
        let ids: Vec<_> = p.items().iter().map(|it| it.id).collect();
        assert_eq!(ids, vec![0, 1, 2, 3]);
    }

    #[test]
    fn replace_mints_fresh_ids_and_resets_cursor_and_marks() {
        let mut p = pl(3, 2);
        p.mark_toggle(1);
        p.replace(
            (0..2).map(|i| Source::File(PathBuf::from(format!("other_{i}.png")))),
            5,
        );
        assert_eq!(p.len(), 2);
        assert_eq!(
            p.items().iter().map(|it| it.id).collect::<Vec<_>>(),
            vec![3, 4],
            "ids continue past the old list's highest id"
        );
        assert_eq!(p.cursor(), 1, "start clamped to the new list");
        assert_eq!(p.marked_count(), 0, "marks named the old items");
        p.replace(std::iter::empty(), 0);
        assert!(p.is_empty());
        assert_eq!(p.current_id(), None);
        p.replace(std::iter::once(Source::File(PathBuf::from("z.png"))), 0);
        assert_eq!(
            p.current_id(),
            Some(5),
            "still monotonic after an empty list"
        );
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
    fn insert_after_cursor_keeps_current() {
        let mut p = pl(3, 0);
        let (idx, item) = p.remove(1).unwrap();
        assert_eq!(p.insert(idx, item), 1, "landed at its original index");
        // The cursor does not jump to the restored item; the caller decides (cull undo calls `go`).
        assert_eq!(p.cursor(), 0);
        assert_eq!(p.current_id(), Some(0));
        assert_eq!(
            p.items().iter().map(|it| it.id).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
    }

    /// One walk does what one call after the other did (T-623), from every cursor.
    #[test]
    fn many_at_once_are_as_one_after_the_other() {
        let shown = |p: &Playlist| {
            let ids: Vec<_> = p.items().iter().map(|it| it.id).collect();
            (ids, p.cursor())
        };
        for start in 0..6 {
            // 0 and 1 leave at the head, 3, and 5 at the end
            for gone in [vec![0, 1, 3, 5], vec![2], vec![0, 1, 2, 3, 4, 5]] {
                let mut one = pl(6, start);
                let back: Vec<(usize, Item)> = gone
                    .iter()
                    .map(|id| (*id as usize, one.items()[*id as usize].clone()))
                    .collect();
                for id in &gone {
                    let i = one.index_of(*id).unwrap();
                    one.remove(i);
                }
                let mut all = pl(6, start);
                all.set_aside(&gone.iter().copied().collect());
                assert_eq!(shown(&all), shown(&one), "{gone:?} from {start}");
                let first = back[0].0;
                for (i, it) in back.clone() {
                    one.insert(i, it);
                }
                assert_eq!(all.insert_all(back), Some(first));
                assert_eq!(shown(&all), shown(&one), "{gone:?} back from {start}");
            }
            let mut p = pl(3, start);
            let new = [(0, "a"), (1, "b"), (1, "c"), (3, "d")];
            let new = new.map(|(i, n)| (i, Source::File(PathBuf::from(n))));
            let was = p.current_id();
            assert_eq!(p.insert_fresh_all(new.to_vec()), [3, 4, 5, 6]);
            assert_eq!(shown(&p).0, [3, 0, 4, 5, 1, 2, 6]);
            assert_eq!(p.current_id(), was, "the shown one stays");
        }
        let mut none = Playlist::new(Vec::<Source>::new(), 0);
        let new = ["a", "b"].map(|n| (0, Source::File(PathBuf::from(n))));
        none.insert_fresh_all(new.to_vec());
        assert_eq!(shown(&none), (vec![0, 1], 0));
        assert_eq!(none.insert_all(Vec::new()), None);
    }

    #[test]
    fn many_are_found_and_changed_in_one_walk() {
        let mut p = pl(4, 0);
        let found = |p: &Playlist, ids: &[ItemId]| -> Vec<(usize, ItemId)> {
            let those = p.those(ids).into_iter();
            those.map(|(i, it)| (i, it.id)).collect()
        };
        assert_eq!(found(&p, &[3, 9, 1]), [(3, 3), (1, 1)], "as they are asked");
        assert_eq!(found(&p, &[2]), [(2, 2)]);
        assert_eq!(found(&p, &[9]), []);
        let (a, b) = (Path::new("img_1.png"), Path::new("img_2.png"));
        assert_eq!(p.with_files([b, a, Path::new("no.png")]), [(a, 1), (b, 2)]);
        // the two names swapped
        p.set_files(HashMap::from([(1, b.into()), (2, a.into()), (9, a.into())]));
        assert_eq!(p.with_files([a, b]), [(b, 1), (a, 2)]);
        p.set_sources(HashMap::from([(0, Source::File("z.png".into()))]));
        assert_eq!(p.items()[0].source.path(), Some(Path::new("z.png")));
    }

    #[test]
    fn remove_before_cursor_keeps_current_item() {
        let mut p = pl(4, 2); // cursor on id 2
        p.remove(0).unwrap();
        assert_eq!(p.cursor(), 1, "cursor shifted down with the removal");
        assert_eq!(p.current_id(), Some(2), "the same image stays current");
    }

    #[test]
    fn remove_after_cursor_keeps_cursor() {
        let mut p = pl(4, 1);
        p.remove(3).unwrap();
        assert_eq!(p.cursor(), 1);
        assert_eq!(p.current_id(), Some(1));
    }

    #[test]
    fn insert_at_or_before_cursor_shifts_and_keeps_current() {
        let mut p = pl(3, 1); // cursor on id 1
        let (idx, item) = p.remove(0).unwrap();
        assert_eq!(p.current_id(), Some(1));
        p.insert(idx, item); // insert BEFORE the cursor
        assert_eq!(p.cursor(), 1);
        assert_eq!(p.current_id(), Some(1));
        // insert AT the cursor: the current item moves up one, still current
        let (idx, item) = p.remove(1).unwrap(); // removes id 1, id 2 slides in
        assert_eq!(p.current_id(), Some(2));
        p.insert(idx, item);
        assert_eq!(p.cursor(), 2);
        assert_eq!(p.current_id(), Some(2));
    }

    #[test]
    fn insert_into_empty_list_makes_it_current() {
        let mut p = pl(1, 0);
        let (idx, item) = p.remove(0).unwrap();
        assert!(p.is_empty());
        assert_eq!(p.insert(idx, item), 0);
        assert_eq!(p.cursor(), 0);
        assert_eq!(p.current_id(), Some(0));
    }

    #[test]
    fn insert_returns_clamped_landing_index() {
        let mut p = pl(2, 0);
        let (_, item) = p.remove(1).unwrap();
        assert_eq!(p.insert(99, item), 1, "clamped to the end");
        assert_eq!(p.len(), 2);
    }

    #[test]
    fn reorder_keeps_the_cursor_ids_and_marks() {
        let mut p = pl(5, 1);
        p.mark_toggle(3);
        p.reorder(&[4, 3, 99, 1]);
        let ids: Vec<_> = p.items().iter().map(|it| it.id).collect();
        // the named ids first (99 is not in the list), then the rest in the list's order
        assert_eq!(ids, vec![4, 3, 1, 0, 2]);
        assert_eq!(p.current_id(), Some(1), "the cursor stays on its picture");
        assert!(p.is_marked(3) && p.marked_count() == 1);
        p.reorder(&[0, 1, 2, 3, 4]);
        assert_eq!(p.cursor(), 1);
        let mut empty = pl(0, 0);
        empty.reorder(&[1, 2]);
        assert!(empty.is_empty());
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

    fn marked(p: &Playlist) -> Vec<ItemId> {
        p.items()
            .iter()
            .filter(|it| p.is_marked(it.id))
            .map(|it| it.id)
            .collect()
    }

    #[test]
    fn a_range_marks_from_the_last_marked_to_the_cursor_either_way() {
        let mut p = pl(8, 0);
        assert_eq!(p.mark_range(), None, "nothing marked: no range");
        p.go(2);
        p.mark_toggle(2);
        p.go(5);
        assert_eq!(p.mark_range(), Some(3));
        assert_eq!(marked(&p), vec![2, 3, 4, 5]);
        // backwards from the new start (5) to 0
        p.go(0);
        assert_eq!(p.mark_range(), Some(2));
        assert_eq!(marked(&p), vec![0, 1, 2, 3, 4, 5]);
        // a range onto the start itself marks nothing new
        assert_eq!(p.mark_range(), Some(0));
    }

    #[test]
    fn a_range_without_its_start_begins_at_the_nearest_mark() {
        let mut p = pl(10, 0);
        p.mark_toggle(1);
        p.mark_toggle(7);
        p.mark_toggle(7); // the last marked, unmarked again: no start kept
        p.mark_toggle(6);
        let idx = p.index_of(6).unwrap();
        p.remove(idx); // the start removed (culled)
        p.go(4); // ids 0..9 without 6: index 4 is id 4
        assert_eq!(p.mark_anchor(), Some(1));
        assert_eq!(p.mark_range(), Some(3));
        assert_eq!(marked(&p), vec![1, 2, 3, 4]);
    }

    #[test]
    fn invert_flips_the_list_and_a_filter_keeps_the_hidden_marks() {
        let mut p = pl(6, 0);
        p.mark_toggle(0);
        p.mark_toggle(3);
        p.mark_toggle(4);
        // a filter hides 3 (marked) and 5 (unmarked)
        let aside = p.set_aside(&HashSet::from([3, 5]));
        p.invert_marks();
        assert_eq!(marked(&p), vec![1, 2]);
        assert_eq!(
            p.mark_anchor(),
            Some(1),
            "id 1, the mark nearest the cursor at 0"
        );
        p.put_back(aside);
        assert!(p.is_marked(3), "hidden and marked: still marked");
        assert!(!p.is_marked(5), "hidden and unmarked: still unmarked");
        // a range with a filter on runs over the shown items only
        let mut q = pl(6, 0);
        q.mark_toggle(0);
        let aside = q.set_aside(&HashSet::from([2]));
        q.go(3); // ids 0, 1, 3, 4, 5: index 3 is id 4
        assert_eq!(q.mark_range(), Some(3));
        assert_eq!(marked(&q), vec![0, 1, 3, 4]);
        q.put_back(aside);
        assert!(!q.is_marked(2));
    }

    #[test]
    fn a_folded_burst_shows_one_and_a_swap_stays_inside_its_burst() {
        // items 2 to 5 share a cell that shows 2
        let mut p = pl(8, 0);
        p.mark_toggle(0);
        p.go(7);
        assert_eq!(p.mark_range_of(|i| !(3..6).contains(&i)), Some(4));
        assert_eq!(marked(&p), vec![0, 1, 2, 6, 7]);
        // two to keep, then the others of the burst
        let mut p = pl(8, 3);
        p.mark_toggle(3);
        p.mark_toggle(4);
        p.mark_toggle(7);
        p.invert_marks_of(|i| (2..6).contains(&i));
        assert_eq!(marked(&p), vec![2, 5, 7], "7 is outside and keeps its mark");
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

    #[test]
    fn every_change_of_the_items_counts_and_a_move_of_the_cursor_does_not() {
        let file = |n: &str| Source::File(PathBuf::from(n));
        let mut pl = Playlist::new(["a", "b", "c"].map(file), 0);
        let mut last = pl.changes();
        let mut changed = |pl: &Playlist, what: &str| {
            assert_ne!(pl.changes(), last, "{what}");
            last = pl.changes();
        };
        pl.append([file("d")]);
        changed(&pl, "append");
        let (at, item) = pl.remove(1).unwrap();
        changed(&pl, "remove");
        pl.insert(at, item);
        changed(&pl, "insert");
        let id = pl.insert_new(0, file("e"));
        changed(&pl, "insert_new");
        pl.set_source(id, file("f"));
        changed(&pl, "set_source");
        let ids: Vec<ItemId> = pl.items().iter().rev().map(|i| i.id).collect();
        pl.reorder(&ids);
        changed(&pl, "reorder");
        let aside = pl.set_aside(&HashSet::from([id]));
        changed(&pl, "set_aside");
        pl.put_back(aside);
        changed(&pl, "put_back");
        pl.replace([file("g")], 0);
        changed(&pl, "replace");
        let was = pl.changes();
        pl.next();
        pl.mark_toggle(id);
        assert_eq!(pl.changes(), was);
        // a mark is no change of the items, but one of the marked ones
        let mut last = pl.marked_changes();
        for step in [
            |pl: &mut Playlist| pl.invert_marks(),
            |pl: &mut Playlist| assert!(pl.mark_range().is_some()),
            |pl: &mut Playlist| pl.clear_marks(),
        ] {
            step(&mut pl);
            assert_ne!(pl.marked_changes(), last);
            last = pl.marked_changes();
        }
        assert_eq!(pl.changes(), was);
    }

    #[test]
    fn set_aside_and_put_back_keep_marks_and_the_shown_item() {
        let mut pl = pl(6, 3);
        let ids: Vec<ItemId> = pl.items().iter().map(|it| it.id).collect();
        pl.mark_toggle(ids[1]);
        pl.mark_toggle(ids[4]);
        // hide 1, 3 (the shown one) and 5: the next kept item after 3 (4) is shown
        let hide: HashSet<ItemId> = [ids[1], ids[3], ids[5]].into_iter().collect();
        let aside = pl.set_aside(&hide);
        assert_eq!(aside.len(), 3);
        assert_eq!(pl.current_id(), Some(ids[4]));
        assert_eq!(pl.marked_count(), 1, "the hidden one's mark waits aside");
        assert_eq!(pl.action_targets(), vec![ids[4]]);
        pl.put_back(aside);
        pl.reorder(&ids);
        assert_eq!(pl.items().iter().map(|it| it.id).collect::<Vec<_>>(), ids);
        assert_eq!(pl.current_id(), Some(ids[4]));
        assert!(pl.is_marked(ids[1]) && pl.is_marked(ids[4]) && pl.marked_count() == 2);
        // hiding the last ones while the last is shown: the new last
        pl.go(5);
        let hide: HashSet<ItemId> = [ids[4], ids[5]].into_iter().collect();
        let aside = pl.set_aside(&hide);
        assert_eq!(pl.current_id(), Some(ids[3]));
        // hiding everything: an empty list, cursor 0
        let all: HashSet<ItemId> = ids.iter().copied().collect();
        let rest = pl.set_aside(&all);
        assert!(pl.is_empty() && pl.cursor() == 0 && aside.len() + rest.len() == 6);
    }
}
