//! The list follows its folder (T-326, D-349, DESIGN 38): an inotify watch on the open folder, and
//! on its subfolders when the list is recursive, through libc (no crate, the plan's R9).
//!
//! A thread reads the kernel's events and sends them in batches ([`Change`]): it waits until the
//! folder has been quiet for [`QUIET`], or [`MOST`] after the batch's first event, so a burst of
//! 500 copies is one or a few batches, not 500 list edits. [`apply`] then puts a batch into the
//! playlist on the window thread: a new picture joins in its sort place, a file that went away
//! leaves (its mark with it), a rename inside the folder keeps the item and its mark. The shown
//! picture never moves.
//!
//! A file joins when it is written and closed (`IN_CLOSE_WRITE`) or moved in (`IN_MOVED_TO`),
//! never at its creation, so a copy still being written is not decoded half-way. A hard link or a
//! symlink made in the folder sends only `IN_CREATE` and is not seen until the folder is opened
//! again (the scan does not list symlinks either).
//!
//! A folder on a mount whose changes made elsewhere send no events (sshfs and every other FUSE
//! mount, NFS, SMB, 9p, Ceph, AFS) is not watched at all; [`FolderWatch::start`] says so
//! ([`Unwatched::Mount`]), and the window's plate shows it (R9).

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::ffi::{CString, OsStr};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::playlist::{Item, Playlist};
use crate::scan::{self, SortKey};
use crate::source::Source;
use crate::ItemId;

/// A batch is sent once the folder was quiet this long.
pub const QUIET: Duration = Duration::from_millis(100);
/// ... or this long after its first event, however busy the folder is.
pub const MOST: Duration = Duration::from_millis(500);

/// Why a folder is not watched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unwatched {
    /// A mount whose changes made elsewhere send no inotify events.
    Mount(&'static str),
    /// The system's inotify limits (`fs.inotify.max_user_watches`, `max_user_instances`).
    Limit,
    /// Any other error, with its text.
    Error(String),
}

impl Unwatched {
    /// The plate's words: `not watched: an sshfs or other FUSE mount`.
    pub fn plate(&self) -> String {
        match self {
            Unwatched::Mount(kind) => format!("not watched: {kind}"),
            Unwatched::Limit => "not watched: the system's inotify limit is reached".to_string(),
            Unwatched::Error(e) => format!("not watched: {e}"),
        }
    }
}

/// The file systems whose changes made on another machine (or by the FUSE server itself) send no
/// inotify events here, by `statfs`'s `f_type` (linux/magic.h).
pub fn eventless_mount(f_type: u32) -> Option<&'static str> {
    match f_type {
        0x6573_5546 => Some("an sshfs or other FUSE mount"),
        0x6969 => Some("an NFS mount"),
        0x517b | 0xfe53_4d42 | 0xff53_4d42 => Some("an SMB mount"),
        0x0102_1997 => Some("a 9p mount"),
        0x00c3_6400 => Some("a Ceph mount"),
        0x5346_414f => Some("an AFS mount"),
        _ => None,
    }
}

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

/// One batch of the folder's changes.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Change {
    /// Files of a listed kind that were written and closed or moved in, in event order.
    pub appeared: Vec<PathBuf>,
    /// Paths that went away: files, and (recursive lists) folders, whose files all leave.
    pub vanished: Vec<PathBuf>,
    /// Renames inside the watched folders, `(from, to)`, where either name is of a listed kind.
    pub renamed: Vec<(PathBuf, PathBuf)>,
    /// The kernel's queue overflowed: events were lost, the list needs a rescan.
    pub overflow: bool,
    /// The watched folder itself was deleted or moved away.
    pub root_gone: bool,
    /// The watch stopped (a subfolder's watch hit the limit): the list no longer follows.
    pub stopped: Option<Unwatched>,
}

impl Change {
    /// Nothing to tell.
    pub fn is_empty(&self) -> bool {
        self.appeared.is_empty()
            && self.vanished.is_empty()
            && self.renamed.is_empty()
            && !self.overflow
            && !self.root_gone
            && self.stopped.is_none()
    }

    /// The batch against the folder as it is when the list takes it. A batch can hold a file's
    /// leaving and its coming back: a cull and its quick undo, or a rename, its undo and its redo,
    /// whose events waited together for blik's own file work to end (plugin-test FD / RN on 0.6.118).
    /// Taken in event order, the leaving would win, and the list would lose a file that is on disk.
    /// So the list ends as the folder is: a vanished path that exists again is dropped, an appeared
    /// one gone again too; a rename whose new name is gone again is dropped, its old name vanished
    /// if that is gone as well; a rename whose old name is back is the new name appearing.
    pub fn settle(&mut self, exists: impl Fn(&Path) -> bool) {
        let mut renamed = Vec::with_capacity(self.renamed.len());
        for (from, to) in std::mem::take(&mut self.renamed) {
            match (exists(&from), exists(&to)) {
                (false, true) => renamed.push((from, to)),
                (true, true) => self.appeared.push(to),
                (false, false) => self.vanished.push(from),
                (true, false) => {}
            }
        }
        self.renamed = renamed;
        self.vanished.retain(|p| !exists(p));
        self.appeared.retain(|p| exists(p));
    }

    /// Every path written the list's way (T-361): the watch names absolute paths, a list started
    /// on `watch/c.jpg` holds `watch/a.jpg`, and the list, the filter and the rescan look paths up
    /// by their exact spelling.
    pub fn respell(&mut self, spelling: &Spelling) {
        if spelling.0.is_empty() {
            return;
        }
        for p in self.appeared.iter_mut().chain(self.vanished.iter_mut()) {
            *p = spelling.spell(p);
        }
        for (from, to) in &mut self.renamed {
            *from = spelling.spell(from);
            *to = spelling.spell(to);
        }
    }
}

/// The list's own spelling of its folders, keyed by their absolute form (T-361). Only folders
/// written otherwise are kept, so a list of absolute paths has none and costs nothing.
#[derive(Debug, Default)]
pub struct Spelling(HashMap<PathBuf, PathBuf>);

impl Spelling {
    /// From the list's paths: each parent folder as written. `std::path::absolute` works on the
    /// words alone (no disk read, a symlink stays a symlink); a bare `c.jpg`'s folder is the cwd.
    pub fn of<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Self {
        let dirs: HashSet<&Path> = paths.into_iter().filter_map(Path::parent).collect();
        let mut map = HashMap::new();
        for d in dirs {
            let abs = if d.as_os_str().is_empty() {
                std::env::current_dir()
            } else {
                std::path::absolute(d)
            };
            if let Ok(abs) = abs {
                if abs != d {
                    map.insert(abs, d.to_path_buf());
                }
            }
        }
        Self(map)
    }

    /// `p` the list's way: its nearest folder the list writes otherwise, with the rest after it;
    /// a path under no such folder stays as it is.
    pub fn spell(&self, p: &Path) -> PathBuf {
        for a in p.ancestors() {
            if let Some(d) = self.0.get(a) {
                return match p.strip_prefix(a) {
                    Ok(rest) if !rest.as_os_str().is_empty() => d.join(rest),
                    _ => d.clone(),
                };
            }
        }
        p.to_path_buf()
    }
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
                        let change = Change {
                            stopped: Some(os_error(e)),
                            ..Change::default()
                        };
                        if tx.send(change).is_ok() {
                            wake();
                        }
                        return;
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
        if fds[0].revents & libc::POLLIN != 0 {
            loop {
                let bytes = buf.len() * 8;
                // SAFETY: `buf` is a live, writable buffer of `bytes` bytes; read writes at most
                // that many and returns how many, or -1.
                let got = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), bytes) };
                if got <= 0 {
                    break; // EAGAIN: all read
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
    if ev.mask & (libc::IN_DELETE_SELF | libc::IN_MOVE_SELF) != 0 {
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

/// What [`apply`] did to the list.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// New items, in the order they joined.
    pub joined: Vec<ItemId>,
    /// Items that left (their files went away, or a picture took a RAW as its companion).
    pub left: Vec<ItemId>,
    /// Items whose file was renamed in place.
    pub renamed: Vec<ItemId>,
    /// Appeared files not joined because `join` was false (a filter is on); they join later.
    pub held: Vec<PathBuf>,
}

/// The list's order for a path that joins: `key` as the scan sorts, `reverse` flipping it.
pub fn sort_cmp(a: &Path, b: &Path, key: SortKey, reverse: bool) -> Ordering {
    let o = match key {
        SortKey::Natural => scan::natural_path_cmp(a, b),
        SortKey::Name => a.cmp(b),
        SortKey::MTime => {
            let t = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            t(a).cmp(&t(b))
        }
        SortKey::Size => {
            let s = |p: &Path| std::fs::metadata(p).map(|m| m.len()).ok();
            s(a).cmp(&s(b))
        }
    };
    if reverse {
        o.reverse()
    } else {
        o
    }
}

/// Put `change` into `list`: leavers first, then renames, then the new pictures, each in its sort
/// place (after the equal ones). The shown picture stays shown while it stays; when it leaves,
/// the next one takes its place. A RAW whose folder holds a picture of its stem does not join (it
/// is that picture's companion, D-056), and a listed RAW leaves when such a picture joins.
/// `join = false` holds the new pictures back (returned in `held`).
pub fn apply(
    list: &mut Playlist,
    change: &Change,
    key: SortKey,
    reverse: bool,
    join: bool,
) -> Applied {
    let mut done = Applied::default();
    let by_path = |list: &Playlist| -> HashMap<PathBuf, ItemId> {
        list.items()
            .iter()
            .filter_map(|it| it.source.path().map(|p| (p.to_path_buf(), it.id)))
            .collect()
    };
    let mut at = by_path(list);
    let mut leave: HashSet<ItemId> = HashSet::new();
    for v in &change.vanished {
        if let Some(id) = at.get(v) {
            leave.insert(*id);
        } else if !scan::is_listed(v) {
            // a folder: every picture under it
            leave.extend(
                at.iter()
                    .filter(|(p, _)| p.starts_with(v))
                    .map(|(_, id)| *id),
            );
        }
    }
    let mut appeared: Vec<PathBuf> = change.appeared.clone();
    for (from, to) in &change.renamed {
        match at.get(from).copied() {
            Some(id) if scan::is_listed(to) => {
                if let Some(other) = at.get(to).copied().filter(|o| *o != id) {
                    leave.insert(other); // the rename replaced another listed file
                }
                list.set_source(id, Source::File(to.clone()));
                at.remove(from);
                at.insert(to.clone(), id);
                done.renamed.push(id);
            }
            Some(id) => {
                leave.insert(id); // renamed to a kind the list does not hold
            }
            None if scan::is_listed(to) => appeared.push(to.clone()),
            None => {}
        }
    }
    let stem_key = |p: &Path| {
        (
            p.parent().map(Path::to_path_buf),
            p.file_stem().map(|s| s.to_os_string()),
        )
    };
    let mut fresh: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<&Path> = HashSet::new();
    for p in &appeared {
        if !at.contains_key(p) && seen.insert(p.as_path()) {
            fresh.push(p.clone());
        }
    }
    // RAW pairs (D-056): the picture shows, the RAW travels with it
    let pictures: HashSet<_> = at
        .keys()
        .chain(fresh.iter())
        .filter(|p| !crate::raw::is_raw_path(p))
        .map(|p| stem_key(p))
        .collect();
    fresh.retain(|p| !crate::raw::is_raw_path(p) || !pictures.contains(&stem_key(p)));
    let fresh_keys: HashSet<_> = fresh
        .iter()
        .filter(|p| !crate::raw::is_raw_path(p))
        .map(|p| stem_key(p))
        .collect();
    if join && !fresh_keys.is_empty() {
        for (p, id) in &at {
            if crate::raw::is_raw_path(p) && fresh_keys.contains(&stem_key(p)) {
                leave.insert(*id);
            }
        }
    }
    if !leave.is_empty() {
        let gone = list.set_aside(&leave);
        done.left = gone.into_iter().map(|(it, _)| it.id).collect();
    }
    if !join {
        done.held = fresh;
        return done;
    }
    for p in fresh {
        let idx = list
            .items()
            .partition_point(|it: &Item| match it.source.path() {
                Some(q) => sort_cmp(q, &p, key, reverse) != Ordering::Greater,
                None => true,
            });
        done.joined.push(list.insert_fresh(idx, Source::File(p)));
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("blik-watch-{name}-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(p: &Path) {
        std::fs::write(p, b"x").unwrap();
    }

    /// `start`, then wait until every watch is in place.
    fn started(dir: &Path, recursive: bool) -> FolderWatch {
        let w = FolderWatch::start(dir, recursive, || {}).unwrap();
        let n = w.ready.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(n >= 1);
        w
    }

    /// Every batch until `done` holds for the merged view, or the deadline.
    fn gather(w: &FolderWatch, mut done: impl FnMut(&Change) -> bool) -> Change {
        let deadline = Instant::now() + Duration::from_secs(10);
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

    fn list_of(dir: &Path, names: &[&str]) -> Playlist {
        Playlist::new(names.iter().map(|n| Source::File(dir.join(n))), 0)
    }

    fn names(list: &Playlist) -> Vec<String> {
        list.items()
            .iter()
            .map(|it| {
                it.source
                    .path()
                    .unwrap()
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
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
        assert!(t.elapsed() < Duration::from_secs(5), "{:?}", t.elapsed());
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

    #[test]
    fn the_shown_picture_stays_while_others_join_and_leave() {
        let d = PathBuf::from("/p");
        let mut list = list_of(&d, &["b.jpg", "d.jpg", "f.jpg"]);
        list.go(1); // d.jpg
        let shown = list.current_id();
        let b = list.items()[0].id;
        list.mark_toggle(b);
        let c = Change {
            appeared: vec![d.join("a.jpg"), d.join("e.jpg"), d.join("a.jpg")],
            vanished: vec![d.join("b.jpg"), d.join("zz.jpg")],
            ..Change::default()
        };
        let a = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["a.jpg", "d.jpg", "e.jpg", "f.jpg"]);
        assert_eq!(list.current_id(), shown);
        assert_eq!(a.joined.len(), 2, "a.jpg once");
        assert_eq!(a.left, vec![b]);
        assert_eq!(list.marked_count(), 0, "the mark left with its picture");
        // the shown picture leaving: the next one takes its place
        let c = Change {
            vanished: vec![d.join("d.jpg")],
            ..Change::default()
        };
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(
            list.current().unwrap().source.path(),
            Some(d.join("e.jpg").as_path())
        );
        // reversed order: the new picture goes in the reversed place
        let mut rev = list_of(&d, &["c.jpg", "a.jpg"]);
        let c = Change {
            appeared: vec![d.join("b.jpg")],
            ..Change::default()
        };
        apply(&mut rev, &c, SortKey::Natural, true, true);
        assert_eq!(names(&rev), ["c.jpg", "b.jpg", "a.jpg"]);
    }

    #[test]
    fn a_file_that_left_and_came_back_in_one_batch_stays_listed() {
        // plugin-test FD on 0.6.118: 1 moved c.jpg out, u moved it back, and both events reached
        // the list in one batch; in event order c.jpg left a list it is still on disk for
        let d = PathBuf::from("/p");
        let on_disk = ["a.jpg", "c.jpg", "e.jpg", "n.jpg"].map(|n| d.join(n));
        let exists = |p: &Path| on_disk.iter().any(|q| q == p);
        let mut list = list_of(&d, &["a.jpg", "c.jpg", "e.jpg"]);
        let mut c = Change {
            vanished: vec![d.join("c.jpg"), d.join("e.jpg"), d.join("gone.jpg")],
            appeared: vec![d.join("c.jpg"), d.join("n.jpg"), d.join("brief.jpg")],
            ..Change::default()
        };
        c.settle(exists);
        assert_eq!(
            c.vanished,
            vec![d.join("gone.jpg")],
            "e.jpg is back on disk"
        );
        assert_eq!(c.appeared, vec![d.join("c.jpg"), d.join("n.jpg")]);
        let done = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["a.jpg", "c.jpg", "e.jpg", "n.jpg"]);
        assert!(done.left.is_empty());
        // without the settle, the same batch loses c.jpg and e.jpg
        let mut raw = list_of(&d, &["a.jpg", "c.jpg", "e.jpg"]);
        let c = Change {
            vanished: vec![d.join("c.jpg"), d.join("e.jpg")],
            appeared: vec![d.join("c.jpg")],
            ..Change::default()
        };
        apply(&mut raw, &c, SortKey::Natural, false, true);
        assert_eq!(names(&raw), ["a.jpg"]);
    }

    #[test]
    fn a_list_written_relative_follows_the_watch_s_absolute_paths() {
        // T-361, h164 step 13: `blik --grid watch/c.jpg` lists watch/a.jpg; the watch names the
        // same file /cwd/watch/a.jpg, and the lookup by spelling never met it
        let rel = Path::new("watch");
        let abs = std::env::current_dir().unwrap().join(rel);
        let batch = Change {
            vanished: vec![abs.join("a.jpg")],
            appeared: vec![abs.join("b.jpg")],
            ..Change::default()
        };
        let mut raw = list_of(rel, &["a.jpg", "c.jpg", "e.jpg"]);
        let done = apply(&mut raw, &batch, SortKey::Natural, false, true);
        assert!(done.left.is_empty(), "0.6.120's signature: joined 1 left 0");
        assert_eq!(done.joined.len(), 1);
        let mut list = list_of(rel, &["a.jpg", "c.jpg", "e.jpg"]);
        let mut c = batch.clone();
        let paths: Vec<PathBuf> = list
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        c.respell(&Spelling::of(paths.iter().map(PathBuf::as_path)));
        assert_eq!(
            c.appeared,
            vec![rel.join("b.jpg")],
            "written the list's way"
        );
        let done = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(done.left.len(), 1);
        let spelled: Vec<_> = list
            .items()
            .iter()
            .filter_map(|it| it.source.path().map(Path::to_path_buf))
            .collect();
        assert_eq!(spelled, ["b.jpg", "c.jpg", "e.jpg"].map(|n| rel.join(n)));
    }

    #[test]
    fn a_spelling_keeps_dot_bare_and_subfolder_forms_and_skips_absolute_lists() {
        let cwd = std::env::current_dir().unwrap();
        let s = Spelling::of([Path::new("./w/c.jpg"), Path::new("x.jpg")]);
        assert_eq!(s.spell(&cwd.join("w/b.jpg")), PathBuf::from("./w/b.jpg"));
        assert_eq!(
            s.spell(&cwd.join("w/sub/d.jpg")),
            PathBuf::from("./w/sub/d.jpg")
        );
        assert_eq!(s.spell(&cwd.join("y.jpg")), PathBuf::from("y.jpg"));
        assert_eq!(
            s.spell(Path::new("/elsewhere/z.jpg")),
            PathBuf::from("/elsewhere/z.jpg")
        );
        let none = Spelling::of([Path::new("/p/a.jpg")]);
        assert!(
            none.0.is_empty(),
            "an absolute list keeps nothing to respell"
        );
    }

    #[test]
    fn a_rename_undone_and_redone_in_one_batch_ends_as_the_folder_is() {
        // plugin-test RN on 0.6.118: F2's rename, u, U, their events in one batch
        let d = PathBuf::from("/p");
        let on_disk = ["new.jpg", "b.jpg", "x.jpg", "y.jpg"].map(|n| d.join(n));
        let exists = |p: &Path| on_disk.iter().any(|q| q == p);
        let mut list = list_of(&d, &["b.jpg", "new.jpg", "s.jpg", "x.jpg"]);
        let shown = list.items()[1].id;
        let mut c = Change {
            renamed: vec![
                (d.join("p1.jpg"), d.join("new.jpg")),
                (d.join("new.jpg"), d.join("p1.jpg")),
                (d.join("p1.jpg"), d.join("new.jpg")),
                // s.jpg -> t.jpg, then t.jpg deleted: s.jpg left
                (d.join("s.jpg"), d.join("t.jpg")),
                // x.jpg -> w.jpg, then copied back: w.jpg is gone, x.jpg stays
                (d.join("x.jpg"), d.join("w.jpg")),
                // b.jpg -> y.jpg with b.jpg back: y.jpg is new
                (d.join("b.jpg"), d.join("y.jpg")),
            ],
            ..Change::default()
        };
        c.settle(exists);
        assert_eq!(
            c.renamed,
            vec![
                (d.join("p1.jpg"), d.join("new.jpg")),
                (d.join("p1.jpg"), d.join("new.jpg"))
            ]
        );
        assert_eq!(c.vanished, vec![d.join("s.jpg")]);
        assert_eq!(c.appeared, vec![d.join("y.jpg")]);
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["b.jpg", "new.jpg", "x.jpg", "y.jpg"]);
        assert!(list.items().iter().any(|it| it.id == shown));
    }

    #[test]
    fn a_rename_keeps_the_item_and_its_mark() {
        let d = PathBuf::from("/p");
        let mut list = list_of(&d, &["a.jpg", "b.jpg"]);
        let a_id = list.items()[0].id;
        list.mark_toggle(a_id);
        let c = Change {
            renamed: vec![
                (d.join("a.jpg"), d.join("z.jpg")),
                (d.join("b.jpg"), d.join("b.txt")),
            ],
            ..Change::default()
        };
        let done = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["z.jpg"]);
        assert_eq!(done.renamed, vec![a_id]);
        assert!(list.is_marked(a_id));
        assert_eq!(done.left.len(), 1, "renamed to a text file: it left");
    }

    #[test]
    fn a_filter_holds_the_new_pictures_and_raws_pair_with_their_pictures() {
        let d = PathBuf::from("/p");
        let mut list = list_of(&d, &["a.jpg", "b.cr2"]);
        let c = Change {
            appeared: vec![d.join("c.jpg")],
            vanished: vec![d.join("a.jpg")],
            ..Change::default()
        };
        let done = apply(&mut list, &c, SortKey::Natural, false, false);
        assert_eq!(done.held, vec![d.join("c.jpg")]);
        assert_eq!(
            names(&list),
            ["b.cr2"],
            "a leaver leaves under a filter too"
        );
        // a RAW beside its picture is the picture's companion; a picture that joins takes the RAW
        let c = Change {
            appeared: vec![d.join("b.jpg"), d.join("e.cr2"), d.join("e.jpg")],
            ..Change::default()
        };
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(names(&list), ["b.jpg", "e.jpg"]);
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

    #[test]
    fn the_eventless_mounts_are_named() {
        assert_eq!(
            eventless_mount(0x6573_5546),
            Some("an sshfs or other FUSE mount")
        );
        assert_eq!(eventless_mount(0x6969), Some("an NFS mount"));
        assert_eq!(eventless_mount(0xff53_4d42), Some("an SMB mount"));
        assert_eq!(eventless_mount(0xef53), None, "ext4 sends its events");
        assert_eq!(eventless_mount(0x9123_683e), None, "btrfs sends its events");
        // the temp folder is a local file system here
        let t = fs_type(&std::env::temp_dir()).unwrap();
        assert_eq!(eventless_mount(t), None, "{t:#x}");
        assert_eq!(
            Unwatched::Mount("an NFS mount").plate(),
            "not watched: an NFS mount"
        );
    }
}
