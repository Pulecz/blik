//! The list's filter (T-200, T-462, DESIGN 46.4): which pictures its words show, what it reads of them.
//! `filter_bar.rs` draws it.
//!
//! The pictures a filter hides leave the playlist (`Playlist::set_aside`) and wait here with their
//! marks; every key, the grid and the counts then act on the shown list without knowing about a
//! filter. They come back (`Playlist::put_back`) in the order the list had when they left
//! (`blik_core::filter::put_back`), or in shift+o's order when it is on.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::Duration;

use eframe::egui;

use blik_core::filter::{self, Facts, ListFilter};
use blik_core::pass::Pass;
use blik_core::playlist::Item;
use blik_core::query::{self, FileFacts, Needs, Query};
use blik_core::tracks::Beside;
use blik_core::ItemId;

use crate::App;

const WORKERS: usize = 4;
/// The files read by the pass act together this often: a frame for each would hold the window.
const BATCH: Duration = Duration::from_millis(60);

/// The filter of the shown list.
#[derive(Default)]
pub(crate) struct FilterRun {
    /// The filter as it is typed. The icons and the fixed filters write into it.
    pub(crate) line: String,
    /// `line` read, what the bar tells of it.
    pub(crate) query: Query,
    /// The one the list follows: `query`, but for a word half typed.
    active: Query,
    /// The hidden items with their marks, in the order they left.
    aside: Vec<(Item, bool)>,
    /// Every id in the list's own order when the filter began (shift+o's base when it was on).
    own: Vec<ItemId>,
    /// The sidecars' facts by path, read once per list, and once for a picture that joins it.
    sidecars: Option<HashMap<PathBuf, Facts>>,
    /// The list's change count when they were last asked for; None while nothing needs them.
    side_asked: Option<u64>,
    /// The read of the sidecars on its thread.
    reading: Option<Receiver<HashMap<PathBuf, Facts>>>,
    /// What the words ask of the files, read so far: `read` of each in `files`.
    files: HashMap<PathBuf, FileFacts>,
    read: Needs,
    pass: Option<Pass<FileFacts>>,
    /// It was said that the languages cannot be read here.
    no_tool_said: bool,
    /// The screenshot pass's result count and the marks' changes when it was applied: more applies it again.
    seen: usize,
    marks_seen: u64,
    /// The picture that was wanted and the one shown in its place, while a filter hides it.
    stand_in: Option<(ItemId, Option<ItemId>)>,
    /// The list's change count when it was asked for unread files.
    asked: Option<u64>,
    said: String,
}

impl FilterRun {
    /// Some word filters.
    pub(crate) fn is_on(&self) -> bool {
        !self.active.is_empty()
    }

    /// The ids set aside now.
    pub(crate) fn aside_ids(&self) -> HashSet<ItemId> {
        self.aside.iter().map(|(it, _)| it.id).collect()
    }

    /// The hidden items by id (shift+o orders the hidden ones too, T-232).
    pub(crate) fn aside_by_id(&self) -> HashMap<ItemId, &Item> {
        self.aside.iter().map(|(it, _)| (it.id, it)).collect()
    }

    pub(crate) fn aside_items(&self) -> impl Iterator<Item = &Item> {
        self.aside.iter().map(|(it, _)| it)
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

    /// `kind:screenshot` is in the filter.
    #[cfg(feature = "wasm")]
    pub(crate) fn asks_screenshots(&self) -> bool {
        self.active.needs().screenshots
    }

    /// What a picture's sidecar tells, once they are read.
    pub(crate) fn sidecar(&self, path: &Path) -> Option<&Facts> {
        self.sidecars.as_ref()?.get(path)
    }

    pub(crate) fn sidecars_read(&self) -> bool {
        self.sidecars.is_some()
    }

    /// The sidecars are read or being read for this list.
    pub(crate) fn sidecars_asked(&self) -> bool {
        self.side_asked.is_some()
    }

    /// The hidden pictures follow the folder too (T-326): one whose file went away leaves with
    /// its mark, a renamed one takes its new name (or leaves, renamed to a kind no list holds);
    /// returns how many left. `list` has taken the change already: a hidden picture whose name one of its pictures has now
    /// leaves too.
    pub(crate) fn follow(
        &mut self,
        change: &blik_core::watch::Change,
        list: &blik_core::Playlist,
    ) -> usize {
        let before = self.aside.len();
        let gone: HashSet<&Path> = change.vanished.iter().map(PathBuf::as_path).collect();
        // itself, or a folder it was in
        let went = |path: &Path| path.ancestors().any(|p| gone.contains(p));
        self.aside
            .retain(|(it, _)| !it.source.path().is_some_and(went));
        if change.renamed.is_empty() || self.aside.is_empty() {
            return before - self.aside.len();
        }
        // all at once: of two names that were swapped, each is the other's new one
        let new: HashMap<&Path, &PathBuf> = change
            .renamed
            .iter()
            .rev()
            .map(|(from, to)| (from.as_path(), to))
            .collect();
        let taken: HashSet<&Path> = change.renamed.iter().map(|(_, to)| to.as_path()).collect();
        let shown: HashSet<&Path> = list
            .items()
            .iter()
            .filter_map(|it| it.source.path())
            .collect();
        self.aside.retain_mut(|(it, _)| {
            let Some(path) = it.source.path() else {
                return true;
            };
            match new.get(path) {
                Some(to) => {
                    it.source = it.source.moved(to.to_path_buf());
                    blik_core::scan::is_listed(to) && !shown.contains(to.as_path())
                }
                None => !(taken.contains(path) && shown.contains(path)),
            }
        });
        before - self.aside.len()
    }
}

impl App {
    /// alt+f (T-330, D-423): one star more asked for, 1 .. 5, then none.
    pub(crate) fn filter_stars(&mut self, ctx: &egui::Context) {
        self.filter_key(query::one_star_more(&self.list_filter.line), ctx);
    }

    /// A key's filter: said again when it is the one that is on (T-601).
    fn filter_key(&mut self, line: String, ctx: &egui::Context) {
        let same = self.list_filter.line == line;
        self.filter_type(line, false, ctx);
        if same && self.status.is_none() {
            self.status = Some(self.list_filter.said.clone());
        }
    }

    /// One of the filters with a command of their own: in place of the line, or its kind in it.
    pub(crate) fn filter_set(&mut self, next: ListFilter, ctx: &egui::Context) {
        self.filter_key(next.applied(&self.list_filter.line), ctx);
    }

    /// The filter is `line` now. While a word of it is `half` typed, the list stays as it is.
    pub(crate) fn filter_type(&mut self, line: String, half: bool, ctx: &egui::Context) {
        let next = Query::parse(&line, query::today());
        self.list_filter.line = line;
        self.list_filter.query = next.clone();
        if half {
            return;
        }
        if next.same(&self.list_filter.active) {
            self.filter_say();
        } else {
            self.filter_follow(next, ctx);
        }
    }

    /// The list shows what `next` shows: the hidden pictures come back, then it hides its own.
    fn filter_follow(&mut self, next: Query, ctx: &egui::Context) {
        let wanted = self.filter_wanted();
        self.filter_restore();
        if let Some(at) = wanted.and_then(|id| self.playlist.index_of(id)) {
            self.playlist.go(at);
        }
        self.list_filter.active = next;
        self.filter_ask(ctx);
        self.filter_apply();
        self.after_reorder();
    }

    /// The picture that was shown before a filter hid it, while its stand-in is still the one shown.
    fn filter_wanted(&self) -> Option<ItemId> {
        let now = self.playlist.current_id();
        match self.list_filter.stand_in {
            Some((wanted, stand_in)) if stand_in == now => Some(wanted),
            _ => now,
        }
    }

    /// Start reading what the filter asks of the pictures and nobody read yet.
    fn filter_ask(&mut self, ctx: &egui::Context) {
        let needs = self.list_filter.active.needs();
        if needs.sidecars && !self.list_filter.sidecars_asked() {
            self.start_sidecar_read(ctx);
        }
        if needs.screenshots {
            self.filter_pass_ready(ctx);
        }
        if !needs.file() {
            return;
        }
        let run = &mut self.list_filter;
        run.asked = Some(self.playlist.changes());
        let read = run.read.with_file_of(needs);
        if read != run.read {
            run.read = read;
            run.files.clear();
            run.pass = None;
        }
        if run.pass.is_some() {
            return;
        }
        let listed = self.playlist.items().iter();
        let paths: Vec<PathBuf> = listed
            .chain(run.aside.iter().map(|(it, _)| it))
            .filter_map(|it| it.source.path())
            .filter(|p| !run.files.contains_key(*p))
            .map(Path::to_path_buf)
            .collect();
        if paths.is_empty() {
            return;
        }
        let wake = ctx.clone();
        let beside = Beside::default();
        let started = Pass::start(
            "blik-filter",
            paths,
            WORKERS,
            move |p: &Path| query::read(p, read, &beside),
            move || wake.request_repaint_after(BATCH),
        );
        match started {
            Ok(pass) => run.pass = Some(pass),
            Err(e) => self.alert(format!("filter: cannot start reading the pictures: {e}")),
        }
    }

    /// blik changed the files of `ids`: they are read again.
    pub(crate) fn filter_edited(&mut self, ids: &HashSet<ItemId>) {
        let run = &mut self.list_filter;
        if run.files.is_empty() && run.asked.is_none() {
            return;
        }
        let edited = self.playlist.items().iter();
        for it in edited.filter(|it| ids.contains(&it.id)) {
            if let Some(path) = it.source.path() {
                run.files.remove(path);
                // and nothing that was read of it before is taken
                (run.asked, run.pass) = (None, None);
            }
        }
    }

    /// The files have these names now, from the first to the second, and what was read of them goes with them (T-624):
    /// times and sharpness as they are; the sidecars and what the filter asked for are read again, a moment later.
    pub(crate) fn names_follow(&mut self, moves: &[(&Path, &Path)]) {
        if moves.is_empty() {
            return;
        }
        blik_core::watch::names_follow(&mut self.cap_times, moves);
        self.cap_changes += 1;
        self.sharp_results.follow(moves);
        let run = &mut self.list_filter;
        for name in moves.iter().flat_map(|(from, to)| [from, to]) {
            if let Some(read) = &mut run.sidecars {
                read.remove(*name);
            }
            run.files.remove(*name);
        }
        // nothing read under the old names is taken; hidden pictures can be all there is to read
        (run.asked, run.pass, run.reading) = (None, None, None);
        run.side_asked = run.side_asked.map(|_| u64::MAX);
    }

    /// `kind:screenshot` needs shift+o's folder pass with the screenshot plugin; it starts here when it has not run.
    /// When it cannot run, every picture stays.
    fn filter_pass_ready(&mut self, ctx: &egui::Context) {
        #[cfg(not(feature = "wasm"))]
        {
            let _ = ctx;
            self.alert("kind:screenshot needs a build with plugins (cargo feature `wasm`)");
        }
        #[cfg(feature = "wasm")]
        if !self.show_screenshot {
            self.alert(
                "kind:screenshot: the screenshot plugin is off ([plugins] wasm, screenshot)",
            );
        } else if let Err(e) = self.start_sharp_pass(ctx) {
            self.alert(format!("kind:screenshot: {e}"));
        }
    }

    /// Read the sidecar of every picture (the shown and the hidden) whose sidecar was not read, on a thread, off the
    /// window's; the filter and the grid's stars (T-330) use the one read.
    pub(crate) fn start_sidecar_read(&mut self, ctx: &egui::Context) {
        let run = &mut self.list_filter;
        run.side_asked = Some(self.playlist.changes());
        let known = |p: &Path| run.sidecars.as_ref().is_some_and(|s| s.contains_key(p));
        let items = self.playlist.items().iter();
        let paths: Vec<PathBuf> = items
            .chain(run.aside.iter().map(|(it, _)| it))
            .filter_map(|it| it.source.path().filter(|p| !known(p)))
            .map(Path::to_path_buf)
            .collect();
        if paths.is_empty() && run.sidecars.is_some() {
            return;
        }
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

    /// Each frame: what was read since the last one, the marks and the screenshot verdicts hide more.
    pub(crate) fn poll_filter(&mut self, ctx: &egui::Context) {
        let mut again = false;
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
                    let run = &mut self.list_filter;
                    run.reading = None;
                    let first = run.sidecars.is_none();
                    run.sidecars.get_or_insert_default().extend(map);
                    again = true;
                    self.ratings_read(first);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.list_filter.reading = None;
                    self.alert("filter: the sidecar read stopped");
                }
            }
        }
        // pictures that came or have another name since (T-624)
        let asked = self.list_filter.side_asked;
        if self.list_filter.reading.is_none()
            && asked.is_some_and(|asked| asked != self.playlist.changes())
        {
            self.start_sidecar_read(ctx);
        }
        if !self.list_filter.is_on() {
            return;
        }
        let mut no_tool = false;
        let run = &mut self.list_filter;
        let needs = run.active.needs();
        if let Some(pass) = &mut run.pass {
            let got = pass.take();
            again |= !got.is_empty();
            no_tool = got
                .iter()
                .any(|r| r.got.tracks.as_ref().is_some_and(|t| t.no_tool));
            run.files.extend(got.into_iter().map(|r| (r.path, r.got)));
            if pass.finished() {
                run.pass = None;
            }
        }
        // once a reading: the rest of it finds nothing either
        if no_tool && !std::mem::replace(&mut run.no_tool_said, true) {
            self.alert(format!(
                "subs: and audio: read a video with ffprobe, which is not there: {}",
                blik_core::os::install("ffmpeg")
            ));
        }
        let run = &self.list_filter;
        again |= needs.screenshots && self.sharp_results.len() != run.seen;
        again |= needs.marks && self.playlist.marked_changes() != run.marks_seen;
        if again {
            if self.filter_apply() {
                self.after_reorder();
            }
            self.filter_say();
        }
        // a file that came or changed since
        let run = &self.list_filter;
        if needs.file() && run.pass.is_none() && run.asked != Some(self.playlist.changes()) {
            self.filter_ask(ctx);
        }
    }

    /// Whether the filter shows `it`; what is not read yet is shown.
    fn filter_shows(&self, it: &Item) -> bool {
        let run = &self.list_filter;
        let label = it.source.label();
        let (no_side, no_file) = (Facts::default(), FileFacts::default());
        let facts = match it.source.path() {
            Some(path) => query::Facts {
                path,
                marked: self.playlist.is_marked(it.id),
                sidecar: run.sidecar(path),
                file: run.files.get(path),
                screenshot: self.sharp_results.screenshot(path),
            },
            // a page of a book, a picture from the net: a name and nothing else
            None => query::Facts {
                path: Path::new(&label),
                marked: self.playlist.is_marked(it.id),
                sidecar: Some(&no_side),
                file: Some(&no_file),
                screenshot: Some(false),
            },
        };
        run.active.shows(&facts) != Some(false)
    }

    /// Hide what the filter does not show, on top of what is hidden already. Whether anything left the list.
    fn filter_apply(&mut self) -> bool {
        if self.list_filter.aside.is_empty() {
            self.list_filter.own = match &self.sharp_base {
                Some(base) => base.clone(),
                None => self.playlist.items().iter().map(|it| it.id).collect(),
            };
        }
        self.list_filter.seen = self.sharp_results.len();
        self.list_filter.marks_seen = self.playlist.marked_changes();
        let items = self.playlist.items().iter();
        let hide: HashSet<ItemId> = items
            .filter(|it| !self.filter_shows(it))
            .map(|it| it.id)
            .collect();
        let any = !hide.is_empty();
        let wanted = self.filter_wanted();
        if any {
            let aside = self.playlist.set_aside(&hide);
            self.list_filter.aside.extend(aside);
        }
        let now = self.playlist.current_id();
        self.list_filter.stand_in = wanted.filter(|w| Some(*w) != now).map(|w| (w, now));
        self.filter_say();
        any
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
            self.apply_order();
        } else {
            self.playlist.reorder(&order);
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

    /// The list's own order is this one now, the hidden ones' too.
    pub(crate) fn own_order_to(&mut self, ids: Vec<ItemId>) {
        if !self.list_filter.aside.is_empty() {
            self.list_filter.own.clone_from(&ids);
        }
        if self.sharp_base.is_some() {
            self.sharp_base = Some(ids);
            self.apply_order();
        } else {
            self.playlist.reorder(&ids);
            self.after_reorder();
        }
    }

    /// How many the list shows, of how many.
    pub(crate) fn filter_count(&self) -> (usize, usize) {
        let shown = self.playlist.len();
        (shown, shown + self.list_filter.hidden())
    }

    /// What the filter still waits for, for the bar.
    pub(crate) fn filter_reading(&self) -> Option<String> {
        use blik_core::sharpness::PassState;
        let needs = self.list_filter.active.needs();
        let left = match &self.list_filter.pass {
            Some(pass) if needs.file() => Some(pass.total() - pass.done()),
            _ if needs.sidecars && self.list_filter.reading.is_some() => {
                Some(self.filter_count().1)
            }
            _ => None,
        };
        match (left, self.sharp_state) {
            (Some(left), _) => Some(format!("{left} still to read")),
            (None, PassState::Running { done, total }) if needs.screenshots => {
                Some(format!("{} still to look at", total.saturating_sub(done)))
            }
            _ => None,
        }
    }

    /// Why the last word of `line` is not read, once it is more than a key and its colon.
    pub(crate) fn filter_problem(&self, line: &str) -> Option<String> {
        let last = line.rsplit(char::is_whitespace).next()?;
        let problems = &self.list_filter.query.problems;
        let bad = problems.iter().find(|b| b.word == last)?;
        (!last.ends_with([':', '=', '<', '>', '.', '|'])).then(|| format!("{last}: {}", bad.why))
    }

    /// `--verbose` and, where the bar is not on screen, the plate: the filter and what it leaves.
    fn filter_say(&mut self) {
        let (shown, total) = self.filter_count();
        let line = self.list_filter.line.trim();
        let mut now = if line.is_empty() {
            format!("filter: all, {total}")
        } else {
            format!("filter: {line}, {shown} of {total}")
        };
        for b in &self.list_filter.query.problems {
            now += &format!("; {}: {}", b.word, b.why);
        }
        if self.list_filter.said == now {
            return;
        }
        if self.verbose {
            println!("blik: {now}");
        }
        if !self.filter_bar_room || line.is_empty() {
            self.status = Some(now.clone());
        }
        self.list_filter.said = now;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blik_core::watch::Change;
    use blik_core::{Playlist, Source};

    /// T-623, the audit's entry 15: each hidden picture was held against each file that went away.
    #[test]
    fn thousands_of_hidden_pictures_follow_their_folder() {
        let dir = Path::new("/no/such/folder");
        let file = |i: usize| dir.join(format!("{}/{i:05}.jpg", i % 10));
        let mut list = Playlist::new((0..20_000).map(|i| Source::File(file(i))), 0);
        let all: HashSet<ItemId> = list.items().iter().map(|it| it.id).collect();
        let mut run = FilterRun {
            aside: list.set_aside(&all),
            ..FilterRun::default()
        };
        let change = Change {
            // every other one of the folders 1 to 9, and the folder 0 with all in it
            vanished: (0..20_000)
                .filter(|i| i % 2 == 1)
                .map(file)
                .chain([dir.join("0")])
                .collect(),
            renamed: vec![(file(2), dir.join("2/new.jpg"))],
            ..Change::default()
        };
        let t = std::time::Instant::now();
        assert_eq!(run.follow(&change, &list), 12_000);
        println!("{:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
        let paths = run.aside_paths();
        assert_eq!(paths.len(), 8_000);
        assert_eq!(paths[0], dir.join("2/new.jpg"));
    }
}
