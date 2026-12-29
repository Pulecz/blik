//! Which folder is open: loading a list, dropping one, following changes on the disk.

use super::args::resolve_sources;
use super::video_view::video_path;
use crate::{filter_bar, list_filter, mtime_of, App};
use blik_core::input::OrderPick;
use blik_core::{scan_dir_with, sort_paths, ItemId, Source};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// A file an external program may rewrite (T-021): polled every 500 ms while it is the shown image.
pub(crate) struct Watch {
    pub(crate) id: ItemId,
    pub(crate) path: PathBuf,
    pub(crate) mtime: Option<std::time::SystemTime>,
    pub(crate) next_check: Instant,
}

/// A folder's pictures and how long the scan took in ms; none where there are more than the limit.
type Scanned = (Option<Vec<PathBuf>>, f64);

/// A folder that a worker reads with those in it (T-626): it can be a whole disk, and the window goes on. Dropped, the
/// worker stops.
pub(crate) struct FolderRead {
    dir: PathBuf,
    recursive: bool,
    rx: mpsc::Receiver<Scanned>,
    stop: Arc<AtomicBool>,
}

impl Drop for FolderRead {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl App {
    /// Open `dir` from the tree / the recent picker: load it, reveal it in the tree, remember it. With the folders in
    /// it, it is the list once it is read.
    pub(crate) fn open_folder(&mut self, dir: PathBuf, recursive: bool) {
        if self.disk_busy() {
            return;
        }
        if recursive {
            self.read_folder(dir, recursive, 0);
            return;
        }
        self.load_dir(dir.clone(), recursive);
        self.folder_opened(&dir);
    }

    fn folder_opened(&mut self, dir: &Path) {
        self.tree.reveal(dir);
        if let Some(e) = self.tree.remember(dir) {
            self.alert(format!("recent: {e}"));
        }
    }

    /// Read `dir` on a worker and open it, unless it holds more than `limit` pictures (0 = no limit).
    pub(crate) fn read_folder(&mut self, dir: PathBuf, recursive: bool, limit: usize) {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (root, stopped, wake) = (dir.clone(), Arc::clone(&stop), self.wake_ctx.clone());
        let spawned = std::thread::Builder::new()
            .name("blik-folder".into())
            .spawn(move || {
                let t = Instant::now();
                let files = blik_core::scan::scan_dir_within(&root, recursive, limit, &stopped);
                if tx.send((files, t.elapsed().as_secs_f64() * 1000.0)).is_ok() {
                    wake.request_repaint();
                }
            });
        match spawned {
            Ok(_) => {
                self.status = Some(format!("reading {} ... - Esc stops", dir.display()));
                self.folder_read = Some(FolderRead {
                    dir,
                    recursive,
                    rx,
                    stop,
                });
            }
            Err(e) => self.alert(format!("cannot read {}: no thread: {e}", dir.display())),
        }
    }

    /// Whether a folder was being read; it is not any more.
    pub(crate) fn end_folder_read(&mut self) -> bool {
        let Some(read) = self.folder_read.take() else {
            return false;
        };
        self.status = None;
        if self.verbose {
            println!("blik: folder read stopped: {}", read.dir.display());
        }
        true
    }

    /// Each frame: the folder that was read becomes the list.
    pub(crate) fn poll_folder_read(&mut self) {
        // a file operation keeps the list it was planned on until it lands
        if self.disk_work().is_some() {
            return;
        }
        let Some(read) = &self.folder_read else {
            return;
        };
        let (files, ms) = match read.rx.try_recv() {
            Ok(scanned) => scanned,
            Err(mpsc::TryRecvError::Empty) => return,
            Err(mpsc::TryRecvError::Disconnected) => (Some(Vec::new()), 0.0),
        };
        let (dir, recursive) = (read.dir.clone(), read.recursive);
        self.folder_read = None;
        if let Some(files) = files {
            self.take_dir(dir.clone(), recursive, None, files, ms);
            self.folder_opened(&dir);
            return;
        }
        // D-148: a slip onto home or a whole disk must not load 100,000 pictures.
        let limit = self.open_folder_limit;
        if self.verbose {
            println!(
                "blik: open_folder refused: {} holds over {limit} images",
                dir.display()
            );
        }
        self.alert(crate::dialog::refusal(&dir, limit, recursive));
    }

    /// F5 (T-459): the shown picture from the disk again, its cached decode and thumbnail dropped.
    pub(crate) fn reload_shown(&mut self) {
        let Some((id, video, name)) = self
            .playlist
            .current()
            .map(|it| (it.id, video_path(&it.source).is_some(), it.source.label()))
        else {
            self.alert("reload: no picture here");
            return;
        };
        if video {
            self.alert("reload: a picture only, a video reads its file as it plays");
            return;
        }
        self.after_disk_edit(id);
        (self.alerted_fail, self.verbose_id) = (None, None);
        (self.info_facts, self.xmp, self.xmp_rx) = (None, None, None);
        self.status = Some(format!("read again: {name}"));
        if self.verbose {
            println!("blik: reload {name}");
        }
    }

    /// Files or folders dropped onto the window from outside (T-011, D-084): opened as the command
    /// line opens them - one file = its folder positioned at it, one folder = the folder (with
    /// `[view] recursive`), several = exactly that set.
    pub(crate) fn open_dropped(&mut self, paths: Vec<PathBuf>) {
        if self.disk_busy() {
            return;
        }
        match paths.as_slice() {
            [] => {}
            [p] if p.is_dir() => self.open_folder(p.clone(), self.view_recursive),
            // Open (ctrl+o) on a comic book opens it as Enter does (T-182, D-237).
            [p] if p.is_file() && blik_core::archive::is_book_name(p) => self.open_book(p.clone()),
            [p] if p.is_file() => {
                let dir = p
                    .parent()
                    .filter(|d| !d.as_os_str().is_empty())
                    .unwrap_or_else(|| Path::new("."))
                    .to_path_buf();
                self.open_folder(dir, false);
                let at = self
                    .playlist
                    .items()
                    .iter()
                    .position(|it| it.source.path() == Some(p.as_path()));
                match at {
                    Some(i) => {
                        self.playlist.go(i);
                        self.on_current_changed();
                    }
                    None => self.alert(format!("not an image blik opens: {}", p.display())),
                }
            }
            many => match resolve_sources(many, false, self.view_recursive) {
                Ok((files, start)) => {
                    let n = files.len();
                    self.playlist
                        .replace(files.into_iter().map(Source::File), start);
                    self.forget_list();
                    self.status = Some(format!("{n} dropped images"));
                    self.on_current_changed();
                }
                Err(e) => self.alert(e),
            },
        }
    }

    /// Load another folder (the tree's Enter / click, v0.5): scan + sort it, swap the list in with fresh
    /// ids, drop every id-keyed cache (prefetch, thumbs, grid textures, the viewer texture) and the undo
    /// record (a restore into a different list would desync it, R-8), then show the first image. The
    /// mode stays (grid stays grid). An empty folder is a legal state: the canvas says so. `recursive`
    /// takes the subfolders too (the tree's shift+Enter).
    pub(crate) fn load_dir(&mut self, dir: PathBuf, recursive: bool) {
        self.load_dir_at(dir, recursive, None);
    }

    /// `load_dir` on the folder's first file (`Some(true)`), its last (`Some(false)`), or the one last
    /// shown there.
    pub(crate) fn load_dir_at(&mut self, dir: PathBuf, recursive: bool, first: Option<bool>) {
        let t = Instant::now();
        let files = scan_dir_with(&dir, recursive);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        self.take_dir(dir, recursive, first, files, ms);
    }

    /// The scanned `files` of `dir` become the list.
    fn take_dir(
        &mut self,
        dir: PathBuf,
        recursive: bool,
        first: Option<bool>,
        mut files: Vec<PathBuf>,
        ms: f64,
    ) {
        // Remember the folder being left (T-012), then return to the file last shown in the new one.
        self.note_session();
        let t = Instant::now();
        sort_paths(&mut files, self.sort, self.sort_reverse);
        let n = files.len();
        let scan_ms = ms + t.elapsed().as_secs_f64() * 1000.0;
        let start = match first {
            Some(true) => 0,
            Some(false) => n.saturating_sub(1),
            None => self
                .session
                .cursor_for(&dir)
                .and_then(|rel| files.iter().position(|f| *f == dir.join(rel)))
                .unwrap_or(0),
        };
        self.playlist
            .replace(files.into_iter().map(Source::File), start);
        self.forget_list();
        self.status = Some(format!(
            "{}: {n} image{}{}",
            dir.display(),
            if n == 1 { "" } else { "s" },
            if recursive { " (recursive)" } else { "" }
        ));
        if self.verbose {
            println!(
                "blik: load_dir {} ({n} images, recursive={recursive}, scan {scan_ms:.1} ms)",
                dir.display()
            );
        }
        self.cur_dir = dir;
        self.cur_recursive = recursive;
        if let Some(why) = self.start_watch() {
            if let Some(s) = &mut self.status {
                s.push_str(&format!(" ({why})"));
            }
        }
        self.on_current_changed();
    }

    /// A new list replaced the old one: drop every id-keyed cache (prefetch, thumbs, grid textures, the
    /// viewer texture) and the way back out of a book. The history stays (files can still go back on
    /// disk), detached from this new list.
    pub(crate) fn forget_list(&mut self) {
        self.folder_read = None; // another list was chosen meanwhile
        self.prefetch.clear();
        self.thumbs.clear();
        self.grid_tex.clear();
        self.book_pages.clear();
        self.book_opening = None;
        self.loupe_full = None;
        self.tex = None;
        self.tiles = None;
        self.tex_key = None;
        self.title_text.clear();
        self.history.detach_all();
        self.grid_shape.new_list();
        self.file_facts.forget();
        self.facts_run = None;
        self.facts_asked = None;
        self.marked_size.forget();
        self.grid_painted = false;
        self.grid_scroll_y = 0.0;
        self.grid_scroll_to_cursor = true;
        self.book_return = None;
        self.rtl = false;
        #[cfg(feature = "video")]
        {
            self.video_hint_shown = false; // once per list (D-245)
        }
        // T-164: the pass and the order belong to the list; the numbers stay for the session
        #[cfg(feature = "wasm")]
        {
            self.sharp_pass = None;
            self.keep_sharp_pending = false;
        }
        self.sharp_state = blik_core::sharpness::PassState::None;
        self.sharp_base = None;
        self.sort_by = OrderPick::Sharpest;
        self.turned = false;
        // T-327: the capture times belong to the list too, and T-328's groups with them
        self.cap_pass = None;
        self.cap_times.clear();
        self.cap_changes += 1;
        self.bursts.new_list();
        self.group_starts.clear();
        self.cap_note = None;
        // T-200: a new list starts unfiltered; the hidden items named the old one
        self.list_filter = list_filter::FilterRun::default();
        self.filter_bar = filter_bar::Bar::default();
        // T-227: a plan waiting for Enter belonged to the list that was shown
        if self.rename_waits() {
            self.rename = None;
        }
        // T-337: so did a fix verb's confirm line
        self.fix_confirm = None;
    }

    /// Remember where the viewer is (T-012, D-088): the shown file becomes the newest place and its
    /// folder's cursor, written to the state file at once. Nothing shown, or `resume = false` = no-op.
    pub(crate) fn note_session(&mut self) {
        if !self.session_resume {
            return;
        }
        let path = self.playlist.current().and_then(|it| it.source.path());
        let spot = path.and_then(|path| {
            let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
            blik_core::session::Spot::of(&self.cur_dir, &abs, self.cur_recursive)
        });
        match spot {
            Some(spot) => self.session.remember(spot, self.session_remember),
            // nowhere to come back to (a book, a page of the web): the view alone
            None if self.view_picked => {}
            None => return,
        }
        self.view_picked = false;
        if let Err(e) = blik_core::session::save(&self.session) {
            eprintln!("blik: session not saved: {e}");
        }
    }
}

impl App {
    /// The watched file (T-021): reload it when its mtime changed; stop watching once another image
    /// is shown. Keeps a 500 ms repaint tick only while something is watched.
    pub(crate) fn poll_watch(&mut self, ctx: &egui::Context) {
        let Some(w) = &mut self.watch else {
            return;
        };
        if self.playlist.current_id() != Some(w.id) {
            self.watch = None;
            return;
        }
        let now = Instant::now();
        if now >= w.next_check {
            w.next_check = now + Duration::from_millis(500);
            let m = mtime_of(&w.path);
            if m.is_some() && m != w.mtime {
                w.mtime = m;
                let (id, name) = (w.id, w.path.file_name().unwrap_or_default().to_owned());
                self.after_disk_edit(id);
                if self.verbose {
                    println!("blik: open_with reloaded {}", name.to_string_lossy());
                }
                self.status = Some(format!(
                    "{} changed on disk - reloaded",
                    name.to_string_lossy()
                ));
            }
        }
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}
