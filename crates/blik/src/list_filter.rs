//! ctrl+f, the list filter (T-200, D-279, DESIGN 28): all -> rated -> labelled -> no screenshots.
//!
//! The pictures a filter hides leave the playlist (`Playlist::set_aside`) and wait here with their
//! marks; every key, the grid and the counts then act on the shown list without knowing about a
//! filter. They come back (`Playlist::put_back`) in the order the list had when they left
//! (`blik_core::filter::put_back`), or in shift+o's order when it is on.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

use eframe::egui;

use blik_core::filter::{self, Facts, ListFilter};
use blik_core::playlist::Item;
use blik_core::ItemId;

use crate::App;

/// The filter of the shown list.
#[derive(Default)]
pub(crate) struct FilterRun {
    pub(crate) state: ListFilter,
    /// The hidden items with their marks, in the order they left.
    aside: Vec<(Item, bool)>,
    /// Every id in the list's own order when the filter began (shift+o's base when it was on).
    own: Vec<ItemId>,
    /// The sidecars' facts by path, read once per list.
    sidecars: Option<HashMap<PathBuf, Facts>>,
    /// The read of the sidecars on its thread.
    reading: Option<Receiver<HashMap<PathBuf, Facts>>>,
    /// The pass's result count the last time no-screenshots was applied: new verdicts apply again.
    seen: usize,
}

impl FilterRun {
    /// The ids set aside now.
    pub(crate) fn aside_ids(&self) -> HashSet<ItemId> {
        self.aside.iter().map(|(it, _)| it.id).collect()
    }

    /// The hidden items by id (shift+o orders the hidden ones too, T-232).
    pub(crate) fn aside_by_id(&self) -> HashMap<ItemId, &Item> {
        self.aside.iter().map(|(it, _)| (it.id, it)).collect()
    }

    /// The files of the hidden pictures (the sharpness and time passes read them too).
    pub(crate) fn aside_paths(&self) -> Vec<PathBuf> {
        self.aside
            .iter()
            .filter_map(|(it, _)| it.source.path().map(Path::to_path_buf))
            .collect()
    }

    /// How many pictures are hidden.
    pub(crate) fn hidden(&self) -> usize {
        self.aside.len()
    }

    /// A picture's sidecar rating of 1 .. 5 for the grid's stars (T-330); `None` until the
    /// sidecars are read, and for no rating, unrated 0 or rejected -1.
    pub(crate) fn stars(&self, path: &Path) -> Option<i32> {
        self.sidecars
            .as_ref()?
            .get(path)?
            .rating
            .filter(|r| (1..=5).contains(r))
    }

    /// What a picture's sidecar tells, once they are read.
    pub(crate) fn sidecar(&self, path: &Path) -> Option<&Facts> {
        self.sidecars.as_ref()?.get(path)
    }

    /// The sidecars are read or being read for this list.
    pub(crate) fn sidecars_asked(&self) -> bool {
        self.sidecars.is_some() || self.reading.is_some()
    }

    /// The hidden pictures follow the folder too (T-326): one whose file went away leaves with
    /// its mark, a renamed one takes its new name (or leaves, renamed to a kind no list holds);
    /// returns how many left.
    pub(crate) fn follow(&mut self, change: &blik_core::watch::Change) -> usize {
        let before = self.aside.len();
        self.aside.retain(|(it, _)| {
            it.source
                .path()
                .is_none_or(|path| !change.vanished.iter().any(|v| path.starts_with(v)))
        });
        for (from, to) in &change.renamed {
            let listed = blik_core::scan::is_listed(to);
            self.aside.retain_mut(|(it, _)| {
                if it.source.path() != Some(from.as_path()) {
                    return true;
                }
                it.source = blik_core::Source::File(to.clone());
                listed
            });
        }
        before - self.aside.len()
    }
}

impl App {
    /// ctrl+f: the next state; the hidden pictures come back first, then the new state hides its own.
    pub(crate) fn filter_next(&mut self, ctx: &egui::Context) {
        let next = self.list_filter.state.next();
        self.filter_set(next, ctx);
    }

    /// alt+f (T-330, D-341 R2): `rated`'s threshold one star up, 1+ .. 5+ and round, and `rated`
    /// on whatever state the filter was in. The threshold stays for the session.
    pub(crate) fn filter_stars(&mut self, ctx: &egui::Context) {
        self.rated_min = filter::next_min_rating(self.rated_min);
        self.filter_set(ListFilter::Rated, ctx);
    }

    /// The filter to `next`: the hidden pictures come back, then `next` hides its own.
    pub(crate) fn filter_set(&mut self, next: ListFilter, ctx: &egui::Context) {
        self.filter_restore();
        self.list_filter.state = next;
        if next == ListFilter::All {
            self.filter_plate();
            return;
        }
        if next.reads_sidecars() && self.list_filter.sidecars.is_none() {
            if self.list_filter.reading.is_none() {
                self.start_sidecar_read(ctx);
            }
            self.status = Some(format!(
                "filter: {}, reading the sidecars of {} pictures ...",
                next.label(self.rated_min),
                self.playlist.len()
            ));
            return;
        }
        if next == ListFilter::NoScreenshots && !self.filter_pass_ready(ctx) {
            return;
        }
        self.filter_apply();
    }

    /// No screenshots needs shift+o's folder pass with the screenshot plugin; it starts here when it
    /// has not run. `false` when it cannot run (the state then shows every picture).
    fn filter_pass_ready(&mut self, ctx: &egui::Context) -> bool {
        #[cfg(not(feature = "wasm"))]
        {
            let _ = ctx;
            self.alert("filter no screenshots needs a build with plugins (cargo feature `wasm`)");
            false
        }
        #[cfg(feature = "wasm")]
        {
            if !self.show_screenshot {
                self.alert(
                    "filter no screenshots: the screenshot plugin is off ([plugins] wasm, screenshot)",
                );
                return false;
            }
            if let Err(e) = self.start_sharp_pass(ctx) {
                self.alert(format!("filter no screenshots: {e}"));
                return false;
            }
            true
        }
    }

    /// Read every picture's sidecar (the shown and the hidden) on a thread, off the window's; the
    /// filter and the grid's stars (T-330) use the one read.
    pub(crate) fn start_sidecar_read(&mut self, ctx: &egui::Context) {
        let paths: Vec<PathBuf> = self
            .playlist
            .items()
            .iter()
            .chain(self.list_filter.aside.iter().map(|(it, _)| it))
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let wake = ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("blik-sidecars".into())
            .spawn(move || {
                let map: HashMap<PathBuf, Facts> = paths
                    .into_iter()
                    .map(|p: PathBuf| {
                        let facts = Facts::of_sidecar(blik_core::xmp::read_sidecar(&p).as_ref());
                        (p, facts)
                    })
                    .collect();
                if tx.send(map).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => self.list_filter.reading = Some(rx),
            Err(e) => self.alert(format!("filter: cannot start the sidecar read: {e}")),
        }
    }

    /// Each frame: the sidecars when they come, and no-screenshots again as the pass gives verdicts.
    pub(crate) fn poll_filter(&mut self) {
        if let Some(rx) = &self.list_filter.reading {
            match rx.try_recv() {
                Ok(map) => {
                    if self.verbose {
                        let with = map.values().filter(|f| **f != Facts::default()).count();
                        println!(
                            "blik: filter sidecars read {} files, {with} with a rating or label",
                            map.len()
                        );
                    }
                    self.list_filter.sidecars = Some(map);
                    self.list_filter.reading = None;
                    if self.list_filter.state.reads_sidecars() {
                        self.filter_apply();
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.list_filter.reading = None;
                    self.alert("filter: the sidecar read stopped");
                }
            }
        }
        if self.list_filter.state == ListFilter::NoScreenshots
            && self.sharp_results.len() != self.list_filter.seen
        {
            self.filter_apply();
        }
    }

    /// Hide what the state does not show (on top of what is hidden already).
    fn filter_apply(&mut self) {
        let state = self.list_filter.state;
        if self.list_filter.aside.is_empty() {
            self.list_filter.own = match &self.sharp_base {
                Some(base) => base.clone(),
                None => self.playlist.items().iter().map(|it| it.id).collect(),
            };
        }
        self.list_filter.seen = self.sharp_results.len();
        let none = HashMap::new();
        let sidecars = self.list_filter.sidecars.as_ref().unwrap_or(&none);
        let hide: HashSet<ItemId> = self
            .playlist
            .items()
            .iter()
            .filter(|it| {
                let path = it.source.path();
                let mut facts = path
                    .and_then(|p| sidecars.get(p))
                    .cloned()
                    .unwrap_or_default();
                facts.screenshot = path.and_then(|p| self.sharp_results.screenshot(p));
                !filter::shows(state, &facts, self.rated_min)
            })
            .map(|it| it.id)
            .collect();
        if !hide.is_empty() {
            let aside = self.playlist.set_aside(&hide);
            self.list_filter.aside.extend(aside);
            self.after_reorder();
        }
        self.filter_plate();
    }

    /// Bring every hidden picture back, in the order they left in (or shift+o's).
    pub(crate) fn filter_restore(&mut self) {
        if self.list_filter.aside.is_empty() {
            return;
        }
        let back: Vec<ItemId> = self.list_filter.aside.iter().map(|(it, _)| it.id).collect();
        let current: Vec<ItemId> = self.playlist.items().iter().map(|it| it.id).collect();
        let order = filter::put_back(&self.list_filter.own, &current, &back);
        self.playlist
            .put_back(std::mem::take(&mut self.list_filter.aside));
        if self.sharp_base.is_some() {
            self.apply_sharp_order();
        } else {
            self.playlist.reorder(&order);
            self.after_reorder();
        }
    }

    /// The list's ids in its own order with the hidden ones in their places: shift+o's base when
    /// it starts while a filter hides pictures.
    #[cfg_attr(not(feature = "wasm"), allow(dead_code))]
    pub(crate) fn own_order_all(&self) -> Vec<ItemId> {
        let current: Vec<ItemId> = self.playlist.items().iter().map(|it| it.id).collect();
        if self.list_filter.aside.is_empty() {
            return current;
        }
        let back: Vec<ItemId> = self.list_filter.aside.iter().map(|(it, _)| it.id).collect();
        filter::put_back(&self.list_filter.own, &current, &back)
    }

    fn filter_plate(&mut self) {
        let shown = self.playlist.len();
        let total = shown + self.list_filter.hidden();
        let mut line = filter::plate(self.list_filter.state, self.rated_min, shown, total);
        if let (
            ListFilter::NoScreenshots,
            blik_core::sharpness::PassState::Running { done, total },
        ) = (self.list_filter.state, self.sharp_state)
        {
            line = format!("{line} (measuring {done} / {total} ...)");
        }
        if self.verbose {
            println!("blik: {line}");
        }
        self.status = Some(line);
    }
}
