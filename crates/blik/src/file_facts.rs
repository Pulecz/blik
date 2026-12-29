//! What stands in the files of the list, their size, their pixels and when they were taken (T-514, T-613, D-510): read
//! off the window's thread and kept while the list is. The names and the details list ask for the pictures on screen,
//! an order by pixels or by size for all of them.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use blik_core::cell_name::{self, Facts};
use blik_core::pass::Pass;
use blik_core::playlist::Item;
use blik_core::ItemId;
use eframe::egui;

const WORKERS: usize = 4;
/// The files of the whole list wake the window together this often: a frame for each would hold it.
const BATCH: Duration = Duration::from_millis(60);

/// Files being read, and whose they are.
struct Reading {
    pass: Pass<Facts>,
    ids: HashMap<PathBuf, ItemId>,
}

impl Reading {
    /// `None` when no thread is to be had: what they tell stays unknown.
    fn start(
        name: &str,
        files: Vec<(PathBuf, ItemId)>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Option<Reading> {
        let paths = files.iter().map(|(p, _)| p.clone()).collect();
        let pass = Pass::start(name, paths, WORKERS, cell_name::read, wake).ok()?;
        let ids = files.into_iter().collect();
        Some(Reading { pass, ids })
    }
}

#[derive(Default)]
pub(crate) struct FileFacts {
    facts: HashMap<ItemId, Facts>,
    /// blik changed these files: what was known of them is shown until they are read again.
    changed: HashSet<ItemId>,
    near: Option<Reading>,
    whole: Option<Reading>,
}

/// The file of `it`, for a pass.
fn file_of(it: &Item) -> Option<(PathBuf, ItemId)> {
    Some((it.source.path()?.to_path_buf(), it.id))
}

impl FileFacts {
    /// `None` until the file is read.
    pub(crate) fn get(&self, id: ItemId) -> Option<&Facts> {
        self.facts.get(&id)
    }

    /// Another list, or its files changed: read again.
    pub(crate) fn forget(&mut self) {
        *self = FileFacts::default();
    }

    /// blik changed the files of `ids`. What a pass reads of them just now may be from before.
    pub(crate) fn edited(&mut self, ids: &HashSet<ItemId>) {
        self.changed.extend(ids);
        self.near = None;
        if let Some(whole) = &mut self.whole {
            whole.ids.retain(|_, of| !ids.contains(of));
        }
    }

    /// Take what `reading` has read; how many files.
    fn take(&mut self, mut reading: Reading) -> (Option<Reading>, usize) {
        let got = reading.pass.take();
        let n = got.len();
        for r in got {
            if let Some(id) = reading.ids.get(&r.path) {
                self.facts.insert(*id, r.got);
                self.changed.remove(id);
            }
        }
        (Some(reading).filter(|r| !r.pass.finished()), n)
    }

    /// A frame of the grid: take what was read, ask for the pictures `on_screen` not read yet. Scrolled away, the
    /// read before stops.
    pub(crate) fn sync<'a>(
        &mut self,
        on_screen: impl Iterator<Item = &'a Item>,
        ctx: &egui::Context,
    ) {
        if let Some(near) = self.near.take() {
            self.near = self.take(near).0;
        }
        let unread: Vec<(PathBuf, ItemId)> = on_screen
            .filter(|it| !self.facts.contains_key(&it.id) || self.changed.contains(&it.id))
            .filter_map(file_of)
            .collect();
        let asked = |p: &PathBuf| self.near.as_ref().is_some_and(|r| r.ids.contains_key(p));
        if unread.iter().all(|(p, _)| asked(p)) {
            return;
        }
        let wake = ctx.clone();
        self.near = Reading::start("blik-names", unread, move || wake.request_repaint());
    }

    /// Read every file of `items` nobody read yet; how many there are.
    pub(crate) fn read_whole<'a>(
        &mut self,
        items: impl Iterator<Item = &'a Item>,
        ctx: &egui::Context,
    ) -> usize {
        let unread: Vec<(PathBuf, ItemId)> = items
            .filter(|it| !self.facts.contains_key(&it.id))
            .filter_map(file_of)
            .collect();
        let n = unread.len();
        self.whole = None;
        if n > 0 {
            let wake = ctx.clone();
            self.whole = Reading::start("blik-facts", unread, move || {
                wake.request_repaint_after(BATCH);
            });
        }
        n
    }

    /// Take what the read of the whole list has: how many files since the last time, and whether it goes on.
    pub(crate) fn take_whole(&mut self) -> (usize, bool) {
        let Some(whole) = self.whole.take() else {
            return (0, false);
        };
        let (rest, n) = self.take(whole);
        self.whole = rest;
        (n, self.whole.is_some())
    }

    /// Nobody waits for the whole list any more.
    pub(crate) fn stop_whole(&mut self) {
        self.whole = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::scratch;
    use blik_core::{Playlist, Source};
    use std::time::Instant;

    fn list(dir: &std::path::Path, n: usize) -> Playlist {
        let paths = (0..n).map(|i| {
            let p = dir.join(format!("{i}.txt"));
            std::fs::write(&p, vec![b'x'; i + 1]).unwrap();
            Source::File(p)
        });
        Playlist::new(paths, 0)
    }

    /// Frames until `done` says so.
    fn until(mut done: impl FnMut() -> bool) {
        let t = Instant::now();
        while !done() {
            assert!(t.elapsed() < Duration::from_secs(120), "never came");
            std::thread::yield_now();
        }
    }

    #[test]
    fn a_file_is_read_once_and_again_after_an_edit_and_its_old_facts_stay_meanwhile() {
        let dir = scratch();
        let list = list(&dir, 6);
        let ctx = egui::Context::default();
        let mut facts = FileFacts::default();
        let ids: Vec<ItemId> = list.items().iter().map(|it| it.id).collect();
        let bytes = |f: &FileFacts, i: usize| f.get(ids[i]).and_then(|f| f.bytes);
        until(|| {
            facts.sync(list.items()[..3].iter(), &ctx);
            (0..3).all(|i| bytes(&facts, i).is_some())
        });
        assert_eq!((bytes(&facts, 2), bytes(&facts, 3)), (Some(3), None));
        facts.sync(list.items()[..3].iter(), &ctx);
        assert!(facts.near.is_none(), "nothing left to read");
        // the whole list: only the three nobody asked for
        assert_eq!(facts.read_whole(list.items().iter(), &ctx), 3);
        until(|| !facts.take_whole().1);
        assert_eq!(bytes(&facts, 5), Some(6));
        assert_eq!(facts.read_whole(list.items().iter(), &ctx), 0);
        std::fs::write(dir.join("1.txt"), b"longer now").unwrap();
        facts.edited(&HashSet::from([ids[1]]));
        assert_eq!(bytes(&facts, 1), Some(2), "what was known stays shown");
        until(|| {
            facts.sync(list.items()[..3].iter(), &ctx);
            bytes(&facts, 1) == Some(10)
        });
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
