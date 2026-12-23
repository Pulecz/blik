//! The list follows its folder (T-326, D-349, DESIGN 38): the window's side of
//! `blik_core::watch`. A watch starts with each folder's list (`load_dir`, and the start on a
//! folder or a file's folder) and stops when another list comes by any path (the playlist's
//! generation). Each frame takes the watch's batches into the list, except while one of blik's
//! own file runs is on its worker: blik moves, renames and restores files itself then, and its
//! own update of the list lands with the run, so the batch waits for it and finds those files
//! already where blik put them (no picture counted twice).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use blik_core::watch::{self, Change, FolderWatch};

use crate::App;

/// The watch on the list's folder.
pub(crate) struct FolderWatchRun {
    watch: FolderWatch,
    /// The playlist's generation it follows.
    generation: u64,
    /// New pictures waiting for the filter to show all again.
    held: Vec<PathBuf>,
}

impl App {
    /// Watch the list's folder (`cur_dir`, with its subfolders when the list is recursive); the
    /// words for the status line when it is not watched.
    pub(crate) fn start_watch(&mut self) -> Option<String> {
        self.folder_watch = None;
        self.folder_list = Some(self.playlist.generation());
        if !self.files_watch {
            if self.verbose {
                println!("blik: watch off ([files] watch = false)");
            }
            return None;
        }
        let wake = self.wake_ctx.clone();
        match FolderWatch::start(&self.cur_dir, self.cur_recursive, move || {
            wake.request_repaint()
        }) {
            Ok(watch) => {
                self.folder_watch = Some(FolderWatchRun {
                    watch,
                    generation: self.playlist.generation(),
                    held: Vec::new(),
                });
                None
            }
            Err(why) => {
                if self.verbose {
                    println!("blik: watch off: {}", why.plate());
                }
                // it will be the same for every folder: said once, then not tried again (DESIGN 47)
                if why == watch::Unwatched::System {
                    self.files_watch = false;
                }
                Some(why.plate())
            }
        }
    }

    /// One of blik's own file runs is on its worker: the watch's batches wait.
    fn own_file_work(&self) -> bool {
        self.cull.is_some()
            || self.edit_run.is_some()
            || self.export.is_some()
            || self.png_copy.is_some()
            || self.png_backs.iter().any(|b| b.job.is_some())
            || self.bulk.is_some()
            || matches!(self.rename, Some(crate::rename::RenameRun::Working(_)))
    }

    /// Each frame: the watch's batches into the list.
    pub(crate) fn poll_folder_watch(&mut self) {
        let Some(run) = &self.folder_watch else {
            return;
        };
        if run.generation != self.playlist.generation() {
            self.folder_watch = None;
            if self.verbose {
                println!("blik: watch stopped (another list)");
            }
            return;
        }
        if let Some(n) = run.watch.try_ready() {
            if self.verbose {
                println!(
                    "blik: watch ready {n} folder{}",
                    if n == 1 { "" } else { "s" }
                );
            }
        }
        if self.own_file_work() {
            return;
        }
        let Some(run) = &mut self.folder_watch else {
            return;
        };
        let filtered = self.list_filter.is_on();
        let mut change = Change::default();
        if !filtered {
            change.appeared = std::mem::take(&mut run.held);
        }
        while let Some(c) = run.watch.try_next() {
            change.appeared.extend(c.appeared);
            change.vanished.extend(c.vanished);
            change.renamed.extend(c.renamed);
            change.overflow |= c.overflow;
            change.root_gone |= c.root_gone;
            if c.stopped.is_some() {
                change.stopped = c.stopped;
            }
        }
        if change.is_empty() {
            return;
        }
        if let Some(why) = change.stopped.take() {
            self.folder_watch = None;
            self.alert(format!(
                "{}: the list no longer follows the folder",
                why.plate()
            ));
            return;
        }
        if change.overflow {
            // the kernel dropped events: the folder as it is now against the list
            change = self.rescan_change();
        }
        // the batch may hold a file's leaving and its coming back (a cull and its undo): the list
        // ends as the folder is now
        change.settle(|p| p.exists());
        if change.is_empty() {
            return;
        }
        // the watch's absolute paths written as the list writes them (T-361)
        change.respell(&self.list_spelling());
        let root_gone = change.root_gone;
        self.take_change(&change, filtered);
        if root_gone {
            self.folder_watch = None;
            self.alert(format!(
                "{} is gone (deleted or moved): the list no longer follows it",
                self.cur_dir.display()
            ));
        }
    }

    /// How the list (and the filter's hidden pictures) write their folders (T-361).
    fn list_spelling(&self) -> watch::Spelling {
        let hidden = self.list_filter.aside_paths();
        watch::Spelling::of(
            self.playlist
                .items()
                .iter()
                .filter_map(|it| it.source.path())
                .chain(hidden.iter().map(PathBuf::as_path)),
        )
    }

    /// The overflow's rescan: what the folder holds now that the list (and the filter's hidden
    /// pictures) lack, and what they hold that the folder no longer does.
    fn rescan_change(&self) -> Change {
        let spelling = self.list_spelling();
        let now: Vec<PathBuf> = blik_core::scan::scan_dir_with(&self.cur_dir, self.cur_recursive)
            .iter()
            .map(|p| spelling.spell(p))
            .collect();
        let on_disk: HashSet<&Path> = now.iter().map(PathBuf::as_path).collect();
        let hidden = self.list_filter.aside_paths();
        let mut known: Vec<&Path> = self
            .playlist
            .items()
            .iter()
            .filter_map(|it| it.source.path())
            .collect();
        known.extend(hidden.iter().map(PathBuf::as_path));
        let known_set: HashSet<&Path> = known.iter().copied().collect();
        Change {
            appeared: now
                .iter()
                .filter(|p| !known_set.contains(p.as_path()))
                .cloned()
                .collect(),
            vanished: known
                .iter()
                .filter(|p| !on_disk.contains(*p))
                .map(|p| p.to_path_buf())
                .collect(),
            ..Change::default()
        }
    }

    /// Put one change into the list, the filter's hidden pictures and the caches.
    fn take_change(&mut self, change: &Change, filtered: bool) {
        for dir in change.folders() {
            self.tree.recount(dir);
        }
        let shown = self.playlist.current_id();
        let done = watch::apply(
            &mut self.playlist,
            change,
            self.sort,
            self.sort_reverse,
            !filtered,
        );
        let hidden_left = self.list_filter.follow(change);
        for id in done.left.iter().chain(&done.renamed) {
            if Some(*id) == self.playlist.current_id() {
                continue; // a renamed shown picture keeps its pixels: the same bytes
            }
            self.prefetch.forget(*id);
            self.thumbs.forget(*id);
            self.grid_tex.remove(id);
        }
        let held = done.held.len();
        if let Some(run) = &mut self.folder_watch {
            run.held.extend(done.held);
        }
        if self.verbose {
            let ms = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_millis())
                .unwrap_or(0);
            println!(
                "blik: watch joined {} left {} renamed {} held {} hidden left {} (list {}) unix_ms={ms}",
                done.joined.len(),
                done.left.len(),
                done.renamed.len(),
                held,
                hidden_left,
                self.playlist.len()
            );
        }
        let mut words = Vec::new();
        if !done.joined.is_empty() {
            words.push(format!("{} new", done.joined.len()));
        }
        let gone = done.left.len() + hidden_left;
        if gone > 0 {
            words.push(format!("{gone} gone"));
        }
        if held > 0 {
            words.push(format!("{held} new waiting for the filter to show all"));
        }
        if !words.is_empty() {
            self.status = Some(format!("the folder changed: {}", words.join(", ")));
        }
        if self.playlist.current_id() != shown {
            self.on_current_changed();
        } else if !done.joined.is_empty() || !done.left.is_empty() {
            self.refocus();
        }
    }
}
