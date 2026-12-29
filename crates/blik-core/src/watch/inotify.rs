//! The watch itself on Linux: inotify through libc (no crate). The rules it follows are in `watch.rs`.

use std::collections::HashMap;
use std::ffi::{CString, OsStr};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use super::{eventless_mount, Change, Unwatched, MOST, QUIET};
use crate::scan;

/// `statfs`'s file system type of `dir`.
pub fn fs_type(dir: &Path) -> std::io::Result<u32> {
    let c = CString::new(dir.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::other("a NUL in the path"))?;
    let mut st = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `c` is a NUL-terminated path that outlives the call; `st` is a buffer of the
    // struct's size that statfs fills; it is read only when statfs returned 0.
    let rc = unsafe { libc::statfs(c.as_ptr(), st.as_mut_ptr()) };
    if rc != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: statfs returned 0, so it wrote the whole struct.
    let st = unsafe { st.assume_init() };
    // f_type is a C long; the magic numbers are 32 bits (SMB's would be negative as an i32)
    Ok((st.f_type as u64 & 0xffff_ffff) as u32)
}

/// A watch on a folder; dropping it stops the thread.
pub struct FolderWatch {
    rx: mpsc::Receiver<Change>,
    /// The watched folder count, once every watch is added (a recursive tree's on the thread).
    ready: mpsc::Receiver<usize>,
    stop: Option<OwnedFd>,
    thread: Option<JoinHandle<()>>,
}

const DIR_MASK: u32 = libc::IN_CLOSE_WRITE
    | libc::IN_MOVED_TO
    | libc::IN_MOVED_FROM
    | libc::IN_DELETE
    | libc::IN_CREATE
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;

impl FolderWatch {
    /// Watch `root` (and its subfolders with `recursive`, on its file system, dot-folders left
    /// out as the scan leaves them); `wake` runs after each batch is sent (the window's repaint).
    pub fn start(
        root: &Path,
        recursive: bool,
        wake: impl Fn() + Send + 'static,
    ) -> Result<FolderWatch, Unwatched> {
        let kind = fs_type(root).map_err(|e| Unwatched::Error(e.to_string()))?;
        if let Some(kind) = eventless_mount(kind) {
            return Err(Unwatched::Mount(kind));
        }
        // SAFETY: inotify_init1 takes flags only; a negative result is an error, checked below.
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(os_error(std::io::Error::last_os_error()));
        }
        // SAFETY: `fd` is a new descriptor this function owns from here on.
        let inotify = unsafe { OwnedFd::from_raw_fd(fd) };
        let root_wd = add_watch(inotify.as_raw_fd(), root).map_err(os_error)?;
        let mut pipe: [libc::c_int; 2] = [-1, -1];
        // SAFETY: `pipe` is a two-int array pipe2 fills; the result is checked.
        if unsafe { libc::pipe2(pipe.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
            return Err(os_error(std::io::Error::last_os_error()));
        }
        // SAFETY: pipe2 succeeded, so both ends are new descriptors owned here.
        let (stop_r, stop_w) =
            unsafe { (OwnedFd::from_raw_fd(pipe[0]), OwnedFd::from_raw_fd(pipe[1])) };
        let mut tree = Tree {
            dirs: HashMap::from([(root_wd, root.to_path_buf())]),
            root_wd,
            recursive,
        };
        let (tx, rx) = mpsc::channel();
        let (ready_tx, ready) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("blik-watch".into())
            .spawn(move || {
                if recursive {
                    // the scan listed the files already; only the folders are new here
                    let top = tree.dirs[&root_wd].clone();
                    if let Err(e) = tree.add_below(inotify.as_raw_fd(), &top) {
                        return stopped(&tx, &wake, e);
                    }
                }
                if ready_tx.send(tree.dirs.len()).is_ok() {
                    wake();
                }
                watch_loop(&inotify, &stop_r, &mut tree, &tx, &wake);
            })
            .map_err(|e| Unwatched::Error(e.to_string()))?;
        Ok(FolderWatch {
            rx,
            ready,
            stop: Some(stop_w),
            thread: Some(thread),
        })
    }

    /// The next batch, if one came.
    pub fn try_next(&self) -> Option<Change> {
        self.rx.try_recv().ok()
    }

    /// The watched folder count once every watch is in place (a file written into a subfolder
    /// before then is seen at the next open); `None` until then, and after it was taken once.
    pub fn try_ready(&self) -> Option<usize> {
        self.ready.try_recv().ok()
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let byte = 1u8;
            // SAFETY: `stop` is the pipe's open write end; one byte from a live local is written.
            let _ = unsafe { libc::write(stop.as_raw_fd(), (&raw const byte).cast(), 1) };
        }
        if let Some(t) = self.thread.take() {
            drop(t.join());
        }
    }
}

fn os_error(e: std::io::Error) -> Unwatched {
    match e.raw_os_error() {
        Some(libc::ENOSPC) | Some(libc::EMFILE) => Unwatched::Limit,
        _ => Unwatched::Error(e.to_string()),
    }
}

fn add_watch(fd: RawFd, dir: &Path) -> std::io::Result<i32> {
    let c = CString::new(dir.as_os_str().as_bytes())
        .map_err(|_| std::io::Error::other("a NUL in the path"))?;
    // SAFETY: `fd` is an open inotify descriptor and `c` a NUL-terminated path, both alive for the
    // call; the result is checked.
    let wd = unsafe { libc::inotify_add_watch(fd, c.as_ptr(), DIR_MASK) };
    if wd < 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(wd)
    }
}

/// The watched folders by watch descriptor.
struct Tree {
    dirs: HashMap<i32, PathBuf>,
    root_wd: i32,
    recursive: bool,
}

impl Tree {
    /// Watch the folders below `top` (and `top` itself), as the scan walks them; returns the
    /// listed files found there (a folder moved in brings its pictures).
    fn add_below(&mut self, fd: RawFd, top: &Path) -> std::io::Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        // a folder on another file system, or one that is a link by now, is none the scan would enter
        let device = |p: &Path| {
            let meta = p
                .symlink_metadata()
                .ok()
                .filter(std::fs::Metadata::is_dir)?;
            Some(std::os::unix::fs::MetadataExt::dev(&meta))
        };
        let root = self.dirs.get(&self.root_wd);
        if root.is_some_and(|r| r != top && device(top).is_none_or(|d| device(r) != Some(d))) {
            return Ok(files);
        }
        let walk = walkdir::WalkDir::new(top)
            .same_file_system(true)
            .into_iter()
            .filter_entry(|e| {
                e.depth() == 0
                    || !e.file_type().is_dir()
                    || !e.file_name().to_string_lossy().starts_with('.')
            })
            .filter_map(Result::ok);
        for e in walk {
            if e.file_type().is_dir() {
                let wd = add_watch(fd, e.path())?;
                self.dirs.insert(wd, e.path().to_path_buf());
            } else if e.file_type().is_file() && scan::is_listed(e.path()) {
                files.push(e.path().to_path_buf());
            }
        }
        Ok(files)
    }

    /// Stop watching the folders at and below `dir` (it left the tree).
    fn drop_below(&mut self, fd: RawFd, dir: &Path) {
        let gone: Vec<i32> = self
            .dirs
            .iter()
            .filter(|(_, p)| p.starts_with(dir))
            .map(|(wd, _)| *wd)
            .collect();
        for wd in gone {
            self.dirs.remove(&wd);
            // SAFETY: `fd` is the open inotify descriptor and `wd` one of its watches; an error
            // (the watch already gone) changes nothing.
            let _ = unsafe { libc::inotify_rm_watch(fd, wd) };
        }
    }

    /// A folder renamed inside the tree: its watches stay, their paths change.
    fn rename_below(&mut self, from: &Path, to: &Path) {
        for p in self.dirs.values_mut() {
            if let Ok(rest) = p.strip_prefix(from) {
                *p = to.join(rest);
            }
        }
    }
}

/// The batch being gathered: the last word on each path wins (a copy written and deleted inside
/// one batch is no news; a file replaced by a new one is no news either).
#[derive(Default)]
struct Pending {
    last: HashMap<PathBuf, bool>,
    order: Vec<PathBuf>,
    renamed: Vec<(PathBuf, PathBuf)>,
    /// A move away waiting for its pair: the cookie, the path, whether it is a folder.
    from: HashMap<u32, (PathBuf, bool)>,
    overflow: bool,
    root_gone: bool,
    first: Option<Instant>,
    latest: Option<Instant>,
}

impl Pending {
    fn note(&mut self, path: PathBuf, appeared: bool) {
        if self.last.insert(path.clone(), appeared).is_none() {
            self.order.push(path);
        }
    }

    fn touched(&mut self, now: Instant) {
        self.first.get_or_insert(now);
        self.latest = Some(now);
    }

    /// How long the poll may wait before the batch is due; `None` = no batch, wait for events.
    fn due_in(&self, now: Instant) -> Option<Duration> {
        let (first, latest) = (self.first?, self.latest?);
        let quiet = (latest + QUIET).saturating_duration_since(now);
        let most = (first + MOST).saturating_duration_since(now);
        Some(quiet.min(most))
    }

    /// The batch; moves away that found no pair are gone (their folders' watches dropped).
    fn take(&mut self, fd: RawFd, tree: &mut Tree) -> Change {
        let mut change = Change {
            renamed: std::mem::take(&mut self.renamed),
            overflow: self.overflow,
            root_gone: self.root_gone,
            ..Change::default()
        };
        for (_, (path, is_dir)) in std::mem::take(&mut self.from) {
            if is_dir {
                tree.drop_below(fd, &path);
                self.note(path, false);
            } else if scan::is_listed(&path) {
                self.note(path, false);
            }
        }
        for path in std::mem::take(&mut self.order) {
            match self.last.remove(&path) {
                Some(true) => change.appeared.push(path),
                Some(false) => change.vanished.push(path),
                None => {}
            }
        }
        *self = Pending::default();
        change
    }
}

/// The last batch: the list no longer follows its folder, for the reason `e`.
fn stopped(tx: &mpsc::Sender<Change>, wake: &dyn Fn(), e: std::io::Error) {
    let change = Change {
        stopped: Some(os_error(e)),
        ..Change::default()
    };
    if tx.send(change).is_ok() {
        wake();
    }
}

fn watch_loop(
    inotify: &OwnedFd,
    stop: &OwnedFd,
    tree: &mut Tree,
    tx: &mpsc::Sender<Change>,
    wake: &dyn Fn(),
) {
    let fd = inotify.as_raw_fd();
    let mut pending = Pending::default();
    // u64-aligned: inotify_event holds 32-bit fields, and the kernel writes whole events
    let mut buf = vec![0u64; 8192];
    loop {
        let timeout = match pending.due_in(Instant::now()) {
            None => -1,
            Some(d) => d.as_millis().min(i32::MAX as u128) as i32,
        };
        let mut fds = [
            libc::pollfd {
                fd,
                events: libc::POLLIN,
                revents: 0,
            },
            libc::pollfd {
                fd: stop.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            },
        ];
        // SAFETY: `fds` is a live array of two pollfd structs, its length passed with it.
        let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, timeout) };
        if n < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return;
        }
        if fds[1].revents != 0 {
            return; // the FolderWatch was dropped
        }
        if fds[0].revents & (libc::POLLERR | libc::POLLNVAL | libc::POLLHUP) != 0 {
            // poll would say so again at once, and for good
            return stopped(tx, wake, std::io::Error::other("the watch broke"));
        }
        if fds[0].revents & libc::POLLIN != 0 {
            loop {
                let bytes = buf.len() * 8;
                // SAFETY: `buf` is a live, writable buffer of `bytes` bytes; read writes at most
                // that many and returns how many, or -1.
                let got = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), bytes) };
                if got <= 0 {
                    let e = std::io::Error::last_os_error();
                    match e.kind() {
                        std::io::ErrorKind::WouldBlock => break, // all read
                        std::io::ErrorKind::Interrupted => continue,
                        _ => return stopped(tx, wake, e),
                    }
                }
                // SAFETY: the first `got` bytes of `buf` were just written by read; u8 has no
                // alignment or validity needs.
                let raw =
                    unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), got as usize) };
                for ev in events(raw) {
                    on_event(fd, tree, &mut pending, &ev);
                }
                pending.touched(Instant::now());
            }
        }
        if pending.due_in(Instant::now()) == Some(Duration::ZERO) {
            let change = pending.take(fd, tree);
            if !change.is_empty() {
                if tx.send(change).is_err() {
                    return;
                }
                wake();
            }
        }
    }
}

/// One kernel event, its name joined to nothing yet.
#[derive(Debug, PartialEq, Eq)]
struct Event {
    wd: i32,
    mask: u32,
    cookie: u32,
    name: Vec<u8>,
}

/// The events in a buffer `read` filled: a 16-byte header (wd, mask, cookie, len) and `len` bytes
/// of a NUL-padded name each.
fn events(raw: &[u8]) -> Vec<Event> {
    let mut out = Vec::new();
    let mut at = 0;
    let word = |i: usize| u32::from_ne_bytes([raw[i], raw[i + 1], raw[i + 2], raw[i + 3]]);
    while at + 16 <= raw.len() {
        let len = word(at + 12) as usize;
        let end = (at + 16 + len).min(raw.len());
        let name = &raw[at + 16..end];
        let name = &name[..name.iter().position(|b| *b == 0).unwrap_or(name.len())];
        out.push(Event {
            wd: word(at) as i32,
            mask: word(at + 4),
            cookie: word(at + 8),
            name: name.to_vec(),
        });
        at = end;
    }
    out
}

fn on_event(fd: RawFd, tree: &mut Tree, pending: &mut Pending, ev: &Event) {
    if ev.mask & libc::IN_Q_OVERFLOW != 0 {
        pending.overflow = true;
        return;
    }
    if ev.mask & libc::IN_IGNORED != 0 {
        tree.dirs.remove(&ev.wd);
        return;
    }
    if ev.mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF | libc::IN_UNMOUNT) != 0 {
        if ev.wd == tree.root_wd {
            pending.root_gone = true;
        }
        return;
    }
    let Some(dir) = tree.dirs.get(&ev.wd) else {
        return;
    };
    if ev.name.is_empty() {
        return;
    }
    let path = dir.join(OsStr::from_bytes(&ev.name));
    let is_dir = ev.mask & libc::IN_ISDIR != 0;
    if is_dir && !tree.recursive {
        return; // a flat list holds no subfolder's pictures
    }
    if is_dir && ev.name.first() == Some(&b'.') {
        return; // the scan prunes dot-folders
    }
    let listed = |p: &Path| scan::is_listed(p);
    if ev.mask & libc::IN_MOVED_FROM != 0 {
        pending.from.insert(ev.cookie, (path, is_dir));
    } else if ev.mask & libc::IN_MOVED_TO != 0 {
        match pending.from.remove(&ev.cookie) {
            Some((from, true)) => {
                // a folder renamed inside the tree: its pictures leave and come back by their
                // new paths (their marks do not follow)
                tree.rename_below(&from, &path);
                pending.note(from, false);
                note_folder(fd, tree, pending, &path);
            }
            Some((from, false)) => {
                if listed(&from) || listed(&path) {
                    pending.renamed.push((from, path));
                }
            }
            None if is_dir => note_folder(fd, tree, pending, &path),
            None if listed(&path) => pending.note(path, true),
            None => {}
        }
    } else if ev.mask & libc::IN_CREATE != 0 {
        if is_dir {
            note_folder(fd, tree, pending, &path);
        }
    } else if ev.mask & libc::IN_CLOSE_WRITE != 0 {
        if listed(&path) {
            pending.note(path, true);
        }
    } else if ev.mask & libc::IN_DELETE != 0 && (is_dir || listed(&path)) {
        pending.note(path, false);
    }
}

/// A folder that came into a recursive tree: watch it and its subfolders, and its pictures join.
fn note_folder(fd: RawFd, tree: &mut Tree, pending: &mut Pending, dir: &Path) {
    match tree.add_below(fd, dir) {
        Ok(files) => {
            for f in files {
                pending.note(f, true);
            }
        }
        Err(e) if matches!(e.raw_os_error(), Some(libc::ENOSPC) | Some(libc::EMFILE)) => {
            pending.overflow = true; // the rescan finds what the walk could not watch
        }
        Err(_) => {} // the folder went away again, or is unreadable: the scan skips it too
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{list_of, names, scratch, touch};
    use super::super::*;
    use super::*;

    /// `start`, then wait until every watch is in place.
    fn started(dir: &Path, recursive: bool) -> FolderWatch {
        let w = FolderWatch::start(dir, recursive, || {}).unwrap();
        let n = w.ready.recv_timeout(crate::testutil::PATIENCE).unwrap();
        assert!(n >= 1);
        w
    }

    /// Every batch until `done` holds for the merged view, or the deadline.
    fn gather(w: &FolderWatch, mut done: impl FnMut(&Change) -> bool) -> Change {
        let deadline = Instant::now() + crate::testutil::PATIENCE;
        let mut all = Change::default();
        while Instant::now() < deadline {
            match w.rx.recv_timeout(Duration::from_millis(50)) {
                Ok(c) => {
                    all.appeared.extend(c.appeared);
                    all.vanished.extend(c.vanished);
                    all.renamed.extend(c.renamed);
                    all.overflow |= c.overflow;
                    all.root_gone |= c.root_gone;
                    if done(&all) {
                        return all;
                    }
                }
                Err(_) => continue,
            }
        }
        panic!("the watch sent too little: {all:?}");
    }

    #[test]
    fn a_file_added_removed_and_renamed_reaches_the_watch() {
        let d = scratch("events");
        touch(&d.join("old.jpg"));
        let w = started(&d, false);
        touch(&d.join("new.png"));
        std::fs::write(d.join("notes.txt"), b"x").unwrap();
        let c = gather(&w, |c| !c.appeared.is_empty());
        assert_eq!(
            c.appeared,
            vec![d.join("new.png")],
            "a text file is no picture"
        );
        std::fs::rename(d.join("old.jpg"), d.join("renamed.jpg")).unwrap();
        let c = gather(&w, |c| !c.renamed.is_empty());
        assert_eq!(c.renamed, vec![(d.join("old.jpg"), d.join("renamed.jpg"))]);
        std::fs::remove_file(d.join("new.png")).unwrap();
        let c = gather(&w, |c| !c.vanished.is_empty());
        assert_eq!(c.vanished, vec![d.join("new.png")]);
        // a download written as .part and renamed to its name is a rename the list reads as a join
        touch(&d.join("dl.jpg.part"));
        std::fs::rename(d.join("dl.jpg.part"), d.join("dl.jpg")).unwrap();
        let c = gather(&w, |c| !c.renamed.is_empty());
        assert_eq!(c.renamed, vec![(d.join("dl.jpg.part"), d.join("dl.jpg"))]);
        let mut list = list_of(&d, &["renamed.jpg"]);
        let a = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(a.joined.len(), 1);
        assert_eq!(names(&list), ["dl.jpg", "renamed.jpg"]);
        drop(w);
        crate::testutil::remove_tree(&d);
    }

    /// auditer 60be224b, 46441a6a, e530cae1: a link moved in joined the list, though the scan lists none.
    #[test]
    fn a_link_or_a_fifo_joins_no_list() {
        let d = scratch("links");
        std::fs::create_dir_all(d.join("in")).unwrap();
        touch(&d.join("real.png"));
        std::os::unix::fs::symlink(d.join("real.png"), d.join("link.png")).unwrap();
        crate::testutil::fifo(&d.join("pipe.png"));
        let w = started(&d.join("in"), true);
        for name in ["link.png", "pipe.png", "real.png"] {
            std::fs::rename(d.join(name), d.join("in").join(name)).unwrap();
        }
        let last = d.join("in/real.png");
        let mut c = gather(&w, |c| c.appeared.contains(&last));
        c.settle(super::super::there, |_, _| false);
        assert_eq!(c.appeared, vec![last]);
    }

    #[test]
    fn a_burst_of_500_comes_in_a_few_batches() {
        let d = scratch("burst");
        let w = started(&d, false);
        let t = Instant::now();
        for i in 0..500 {
            touch(&d.join(format!("p{i:03}.jpg")));
        }
        let mut batches = 0;
        let c = gather(&w, |c| {
            batches += 1;
            c.appeared.len() >= 500
        });
        assert_eq!(c.appeared.len(), 500);
        let unique: HashSet<_> = c.appeared.iter().collect();
        assert_eq!(unique.len(), 500);
        assert!(batches <= 10, "{batches} batches for 500 files");
        assert!(t.elapsed() < crate::testutil::PATIENCE, "{:?}", t.elapsed());
        let mut list = Playlist::new(std::iter::empty(), 0);
        let a = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(a.joined.len(), 500);
        assert_eq!(names(&list)[..2], ["p000.jpg", "p001.jpg"]);
        drop(w);
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn a_recursive_watch_follows_a_new_subfolder_and_leaves_dot_folders_out() {
        let d = scratch("recursive");
        std::fs::create_dir(d.join("sub")).unwrap();
        let w = started(&d, true);
        touch(&d.join("sub").join("a.jpg"));
        let c = gather(&w, |c| !c.appeared.is_empty());
        assert_eq!(c.appeared, vec![d.join("sub").join("a.jpg")]);
        std::fs::create_dir(d.join("new")).unwrap();
        touch(&d.join("new").join("b.jpg"));
        let c = gather(&w, |c| c.appeared.contains(&d.join("new").join("b.jpg")));
        assert!(c.appeared.contains(&d.join("new").join("b.jpg")));
        std::fs::create_dir(d.join(".cache")).unwrap();
        touch(&d.join(".cache").join("c.jpg"));
        touch(&d.join("last.jpg"));
        let c = gather(&w, |c| c.appeared.contains(&d.join("last.jpg")));
        assert!(
            !c.appeared.iter().any(|p| p.starts_with(d.join(".cache"))),
            "{c:?}"
        );
        crate::testutil::remove_tree(&d.join("new"));
        let c = gather(&w, |c| c.vanished.contains(&d.join("new")));
        let mut list = list_of(&d, &["last.jpg", "new/b.jpg", "sub/a.jpg"]);
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(
            names(&list),
            ["last.jpg", "a.jpg"],
            "the folder's pictures left"
        );
        drop(w);
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn a_flat_watch_ignores_subfolders_and_says_when_the_folder_goes() {
        let d = scratch("flat");
        let top = d.join("top");
        std::fs::create_dir(&top).unwrap();
        let w = started(&top, false);
        std::fs::create_dir(top.join("sub")).unwrap();
        touch(&top.join("sub").join("a.jpg"));
        touch(&top.join("b.jpg"));
        let c = gather(&w, |c| !c.appeared.is_empty());
        assert_eq!(c.appeared, vec![top.join("b.jpg")]);
        std::fs::rename(&top, d.join("moved")).unwrap();
        let c = gather(&w, |c| c.root_gone);
        assert!(c.root_gone);
        drop(w);
        crate::testutil::remove_tree(&d);
    }

    /// The kernel sends it for every watch on the disk, asked for or not.
    #[test]
    fn a_disk_taken_out_ends_the_watch() {
        let gone = |wd| {
            let mut tree = Tree {
                dirs: HashMap::from([(1, "/mnt/card".into()), (2, "/mnt/card/sub".into())]),
                root_wd: 1,
                recursive: true,
            };
            let mut pending = Pending::default();
            let ev = Event {
                wd,
                mask: libc::IN_UNMOUNT,
                cookie: 0,
                name: Vec::new(),
            };
            on_event(-1, &mut tree, &mut pending, &ev);
            pending.root_gone
        };
        assert!(gone(1) && !gone(2));
    }

    #[test]
    fn the_event_reader_splits_names_and_padding() {
        let mut raw = Vec::new();
        for (wd, mask, name) in [
            (1i32, libc::IN_CLOSE_WRITE, &b"a.jpg"[..]),
            (2, libc::IN_DELETE, b""),
        ] {
            let mut padded = name.to_vec();
            if !padded.is_empty() {
                padded.resize(16, 0);
            }
            raw.extend_from_slice(&wd.to_ne_bytes());
            raw.extend_from_slice(&mask.to_ne_bytes());
            raw.extend_from_slice(&7u32.to_ne_bytes());
            raw.extend_from_slice(&(padded.len() as u32).to_ne_bytes());
            raw.extend_from_slice(&padded);
        }
        let ev = events(&raw);
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].name, b"a.jpg");
        assert_eq!((ev[0].wd, ev[0].cookie), (1, 7));
        assert!(ev[1].name.is_empty());
    }
}
