//! The watch itself on macOS: FSEvents on the open folder. What its events mean for the list is in `news.rs`; the rules
//! all systems follow are in `watch.rs`.
//!
//! FSEvents tells which path something happened to, and in one event all that happened to it lately. So the disk is asked
//! what is there now, and a rename is known by the file's number, which its old and its new name share.

use objc2_foundation::{ns_string, NSString};
use std::ffi::{c_void, CString};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use super::news::{News, What};
use super::{Change, Unwatched};

type Ref = *const c_void;

/// FSEvents.h's FSEventStreamContext.
#[repr(C)]
struct Context {
    version: isize,
    info: *mut c_void,
    retain: Ref,
    release: Ref,
    describe: Ref,
}

type Callback = extern "C" fn(Ref, *mut c_void, usize, Ref, *const u32, *const u64);

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFTypeArrayCallBacks: c_void;
    fn CFRelease(of: Ref);
    fn CFStringCreateWithFileSystemRepresentation(alloc: Ref, path: *const i8) -> Ref;
    fn CFArrayCreate(alloc: Ref, of: *const Ref, count: isize, callbacks: Ref) -> Ref;
    fn CFArrayGetValueAtIndex(of: Ref, at: isize) -> Ref;
    fn CFDictionaryGetValue(of: Ref, key: Ref) -> Ref;
    fn CFNumberGetValue(of: Ref, kind: isize, to: *mut c_void) -> u8;
}

#[link(name = "CoreServices", kind = "framework")]
extern "C" {
    #[rustfmt::skip]
    fn FSEventStreamCreate(
        alloc: Ref,
        call: Callback,
        context: *const Context,
        paths: Ref,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> Ref;
    fn FSEventStreamSetDispatchQueue(stream: Ref, queue: Ref);
    fn FSEventStreamStart(stream: Ref) -> u8;
    fn FSEventStreamStop(stream: Ref);
    fn FSEventStreamInvalidate(stream: Ref);
    fn FSEventStreamRelease(stream: Ref);
}

extern "C" {
    fn dispatch_queue_create(name: *const i8, attr: Ref) -> Ref;
    fn dispatch_sync_f(queue: Ref, context: *mut c_void, work: extern "C" fn(*mut c_void));
    fn dispatch_release(queue: Ref);
}

const MUST_SCAN: u32 = 0x1 | 0x2 | 0x4;
const ROOT_CHANGED: u32 = 0x20;
const UNMOUNT: u32 = 0x80;
const CREATED: u32 = 0x100;
const REMOVED: u32 = 0x200;
const RENAMED: u32 = 0x800;
const MODIFIED: u32 = 0x1000;

/// One event: the whole path, what happened to it, the file's number.
struct Event {
    path: PathBuf,
    flags: u32,
    ino: u64,
}

/// A watch on a folder; dropping it stops the stream and the thread.
pub struct FolderWatch {
    rx: mpsc::Receiver<Change>,
    ready: std::cell::Cell<Option<usize>>,
    stream: Option<Stream>,
    thread: Option<JoinHandle<()>>,
}

/// A running stream, its queue, and the sender its callback writes to.
struct Stream {
    stream: Ref,
    queue: Ref,
    tx: *mut mpsc::Sender<Vec<Event>>,
}

extern "C" fn told(
    _: Ref,
    tx: *mut c_void,
    n: usize,
    paths: Ref,
    flags: *const u32,
    _: *const u64,
) {
    // FSEvents.h's kFSEventStreamEventExtendedDataPathKey and ...FileIDKey; an NSString is a CFString
    let path_key: Ref = std::ptr::from_ref(ns_string!("path")).cast();
    let id_key: Ref = std::ptr::from_ref(ns_string!("fileID")).cast();
    let mut events = Vec::with_capacity(n);
    for i in 0..n {
        // SAFETY: FSEvents gives `n` flags and, by the stream's own flags, a CFArray of `n` dictionaries with these two
        // keys; all of it lives until this function returns, and the texts and numbers are copied
        unsafe {
            let of = CFArrayGetValueAtIndex(paths, i as isize);
            let path = CFDictionaryGetValue(of, path_key);
            let id = CFDictionaryGetValue(of, id_key);
            const SINT64: isize = 4;
            let mut ino = 0i64;
            if !id.is_null() {
                CFNumberGetValue(id, SINT64, (&raw mut ino).cast());
            }
            events.push(Event {
                path: path_of(path).unwrap_or_default(),
                flags: *flags.add(i),
                ino: ino as u64,
            });
        }
    }
    // SAFETY: the sender `Stream` made, dropped only after the last call of this function
    let tx = unsafe { &*tx.cast::<mpsc::Sender<Vec<Event>>>() };
    crate::besteffort::send(tx, events);
}

/// # Safety
/// `text` is a live CFString or null.
unsafe fn path_of(text: Ref) -> Option<PathBuf> {
    if text.is_null() {
        return None;
    }
    // SAFETY: a live CFString, which is an NSString; its own letters, where the file system's way of asking takes accents apart
    Some(unsafe { &*text.cast::<NSString>() }.to_string().into())
}

impl Stream {
    fn start(root: &Path, tx: mpsc::Sender<Vec<Event>>) -> Result<Stream, Unwatched> {
        const CF_TYPES: u32 = 0x1;
        const NO_DEFER: u32 = 0x2;
        const WATCH_ROOT: u32 = 0x4;
        const FILE_EVENTS: u32 = 0x10;
        const EXTENDED: u32 = 0x40;
        const SINCE_NOW: u64 = u64::MAX;
        let error = |what: &str| Unwatched::Error(what.to_string());
        let path =
            CString::new(root.as_os_str().as_bytes()).map_err(|_| error("a NUL in the path"))?;
        // only who watches a disk's top folder is told that it is out; the system's own disk stays in
        // SAFETY: a struct of plain numbers and letters, for which zeros are a value
        let mut on: libc::statfs = unsafe { std::mem::zeroed() };
        // SAFETY: a live C string and a live struct, which the call fills
        unsafe { libc::statfs(path.as_ptr(), &mut on) };
        // SAFETY: statfs ends the name with a NUL, and zeros are one
        let top = unsafe { std::ffi::CStr::from_ptr(on.f_mntonname.as_ptr()) };
        let at = Path::new(std::ffi::OsStr::from_bytes(top.to_bytes()));
        let top = if at != Path::new("/") && root.starts_with(at) {
            top
        } else {
            path.as_c_str()
        };
        let none = std::ptr::null();
        // SAFETY: each object is looked at before it is used and released once; the stream keeps the paths and the queue
        // it needs; the sender stays until `drop`, or goes here when no stream was made
        unsafe {
            let name = CFStringCreateWithFileSystemRepresentation(none, path.as_ptr());
            if name.is_null() {
                return Err(error("macOS cannot read the folder's name"));
            }
            let top = CFStringCreateWithFileSystemRepresentation(none, top.as_ptr());
            let names = [name, top];
            let n = if top.is_null() { 1 } else { 2 };
            let paths = CFArrayCreate(none, names.as_ptr(), n, &raw const kCFTypeArrayCallBacks);
            for name in &names[..n as usize] {
                CFRelease(*name);
            }
            let tx = Box::into_raw(Box::new(tx));
            let context = Context {
                version: 0,
                info: tx.cast(),
                retain: none,
                release: none,
                describe: none,
            };
            let flags = CF_TYPES | NO_DEFER | WATCH_ROOT | FILE_EVENTS | EXTENDED;
            let stream = FSEventStreamCreate(none, told, &context, paths, SINCE_NOW, 0.05, flags);
            CFRelease(paths);
            if stream.is_null() {
                drop(Box::from_raw(tx));
                return Err(error("FSEvents gives no stream"));
            }
            let queue = dispatch_queue_create(c"blik-watch".as_ptr(), none);
            FSEventStreamSetDispatchQueue(stream, queue);
            let made = Stream { stream, queue, tx };
            if FSEventStreamStart(stream) == 0 {
                return Err(error("FSEvents does not start"));
            }
            Ok(made)
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        extern "C" fn nothing(_: *mut c_void) {}
        // SAFETY: the stream and its queue, stopped and released once. The empty work runs after any callback that was
        // under way, so nobody uses the sender when it goes
        unsafe {
            FSEventStreamStop(self.stream);
            FSEventStreamInvalidate(self.stream);
            dispatch_sync_f(self.queue, std::ptr::null_mut(), nothing);
            FSEventStreamRelease(self.stream);
            dispatch_release(self.queue);
            drop(Box::from_raw(self.tx));
        }
    }
}

impl FolderWatch {
    /// Watch `root` (and what is below it with `recursive`); `wake` runs after each batch is sent.
    pub fn start(
        root: &Path,
        recursive: bool,
        wake: impl Fn() + Send + 'static,
    ) -> Result<FolderWatch, Unwatched> {
        let error = |e: std::io::Error| Unwatched::Error(e.to_string());
        if !crate::os::on_this_mac(root).map_err(error)? {
            return Err(Unwatched::Mount("a network or FUSE mount"));
        }
        // FSEvents names files by their folder's real path
        let real = root.canonicalize().map_err(error)?;
        let (told, events) = mpsc::channel();
        let stream = Stream::start(&real, told)?;
        let (tx, rx) = mpsc::channel();
        let mut w = Watching {
            news: News::new(root.to_path_buf(), recursive),
            real,
            recursive,
        };
        let thread = std::thread::Builder::new()
            .name("blik-watch".into())
            .spawn(move || w.run(&events, &tx, &wake))
            .map_err(error)?;
        Ok(FolderWatch {
            rx,
            ready: Some(1).into(),
            stream: Some(stream),
            thread: Some(thread),
        })
    }

    /// The next batch, if one came.
    pub fn try_next(&self) -> Option<Change> {
        self.rx.try_recv().ok()
    }

    /// 1 once: the folder is watched, and what is below it with it, as soon as `start` returns.
    pub fn try_ready(&self) -> Option<usize> {
        self.ready.take()
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        // the sender goes with the stream, and the thread ends with the sender
        self.stream = None;
        if let Some(t) = self.thread.take() {
            drop(t.join());
        }
    }
}

struct Watching {
    news: News,
    real: PathBuf,
    recursive: bool,
}

impl Watching {
    fn run(
        &mut self,
        events: &mpsc::Receiver<Vec<Event>>,
        tx: &mpsc::Sender<Change>,
        wake: &dyn Fn(),
    ) {
        loop {
            let got = match self.news.due_in(Instant::now()) {
                Some(d) => events.recv_timeout(d),
                None => events
                    .recv()
                    .map_err(|_| mpsc::RecvTimeoutError::Disconnected),
            };
            match got {
                Ok(events) => self.take(&events),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return, // the FolderWatch was dropped
            }
            if !self.news.is_due(Instant::now()) {
                continue;
            }
            let change = self.news.batch(Instant::now(), written);
            if change.is_empty() {
                continue;
            }
            let gone = change.root_gone;
            if tx.send(change).is_err() {
                return;
            }
            wake();
            if gone {
                return;
            }
        }
    }

    fn take(&mut self, events: &[Event]) {
        let now = Instant::now();
        let mut paired = std::collections::HashSet::new();
        // where each renamed file lies now, looked for once: with a thousand renames in a batch, not a thousand times
        let mut renamed = None;
        for e in events {
            if e.flags & MUST_SCAN != 0 {
                // the stream hears the whole disk, and what was lost elsewhere on it is no news
                if self.real.starts_with(&e.path) || e.path.starts_with(&self.real) {
                    self.news.overflow(now);
                }
                continue;
            }
            if e.flags & UNMOUNT != 0 && self.real.starts_with(&e.path) {
                self.news.gone(now); // the empty folder a disk lay on may still be there
                continue;
            }
            if e.flags & ROOT_CHANGED != 0 {
                if !self.real.is_dir() {
                    self.news.gone(now);
                }
                continue;
            }
            let Some(below) = self.below(&e.path) else {
                continue;
            };
            let there = lies_at(&e.path);
            // under this name lies another file now, or none
            let left = there != Some(e.ino);
            if e.flags & RENAMED != 0 && left && !paired.contains(&e.ino) {
                let places = renamed.get_or_insert_with(|| places_now(events));
                let to = places.get(&e.ino).filter(|to| **to != e.path);
                if let Some(to) = to.and_then(|to| self.below(to)) {
                    paired.insert(e.ino);
                    // a half in a dot-folder is not told on, and the other must not wait for it
                    let whole = !in_dot_folder(below) && !in_dot_folder(to);
                    let (from_is, to_is) = match whole {
                        true => (What::RenamedFrom, What::RenamedTo),
                        false => (What::Removed, What::Added),
                    };
                    self.news.take_below(from_is, below, now);
                    self.news.take_below(to_is, to, now);
                    continue;
                }
            }
            if there.is_none() {
                if e.flags & (REMOVED | RENAMED) != 0 {
                    self.news.take_below(What::Removed, below, now);
                }
            } else if !left && !(e.flags & RENAMED != 0 && paired.contains(&e.ino)) {
                if e.flags & (CREATED | RENAMED) != 0 {
                    self.news.take_below(What::Added, below, now);
                } else if e.flags & MODIFIED != 0 {
                    self.news.take_below(What::Modified, below, now);
                }
            }
        }
    }

    /// The path below the watched folder, when it is one the list looks at.
    fn below<'a>(&self, path: &'a Path) -> Option<&'a Path> {
        let below = path.strip_prefix(&self.real).ok()?;
        let depth = below.components().count();
        (depth == 1 || depth > 1 && self.recursive).then_some(below)
    }
}

/// The renamed files of `events` by their numbers, each with the first name it lies under.
fn places_now(events: &[Event]) -> std::collections::HashMap<u64, &Path> {
    let mut out = std::collections::HashMap::new();
    for e in events.iter().filter(|e| e.flags & RENAMED != 0) {
        if !out.contains_key(&e.ino) && lies_at(&e.path) == Some(e.ino) {
            out.insert(e.ino, &*e.path);
        }
    }
    out
}

/// The number of the file whose name is `path` to the letter.
fn lies_at(path: &Path) -> Option<u64> {
    let ino = path.symlink_metadata().ok()?.ino();
    super::named_so(path).then_some(ino)
}

fn in_dot_folder(below: &Path) -> bool {
    let parts = below.parent().into_iter().flatten();
    parts.into_iter().any(|p| p.as_bytes().starts_with(b"."))
}

/// Whether nobody writes `path` any more. macOS does not say, so a file counts as whole once it stood still for a moment.
// shortcut: a copy that stalls longer than this joins half-way, ask libproc who holds the file if that is ever seen
fn written(path: &Path) -> bool {
    const STILL: Duration = Duration::from_millis(250);
    let changed = path.metadata().and_then(|m| m.modified());
    // a time that lies ahead says nothing
    changed.map_or(true, |t| {
        SystemTime::now()
            .duration_since(t)
            .map_or(true, |d| d >= STILL)
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::{list_of, names, scratch, touch};
    use super::super::*;
    use super::*;

    fn started(dir: &Path, recursive: bool) -> FolderWatch {
        // what was made just before a stream starts may still be told by it
        std::thread::sleep(Duration::from_millis(300));
        FolderWatch::start(dir, recursive, || {}).unwrap()
    }

    /// Every batch until `done` holds for all of them together.
    fn gather(w: &FolderWatch, mut done: impl FnMut(&Change) -> bool) -> Change {
        let mut all = Change::default();
        while !done(&all) {
            let c =
                w.rx.recv_timeout(crate::testutil::PATIENCE)
                    .unwrap_or_else(|e| panic!("{e}: {all:?}"));
            all.appeared.extend(c.appeared);
            all.vanished.extend(c.vanished);
            all.renamed.extend(c.renamed);
            all.root_gone |= c.root_gone;
        }
        all
    }

    #[test]
    fn a_file_added_removed_and_renamed_reaches_the_watch() {
        let d = scratch("events");
        touch(&d.join("old.jpg"));
        let w = started(&d, false);
        touch(&d.join("new: 1.png")); // a colon is a letter like any other here
        touch(&d.join("notes.txt"));
        let c = gather(&w, |c| !c.appeared.is_empty());
        assert_eq!(
            c.appeared,
            [d.join("new: 1.png")],
            "a text file is no picture"
        );
        std::fs::rename(d.join("old.jpg"), d.join("renamed.jpg")).unwrap();
        let c = gather(&w, |c| !c.renamed.is_empty());
        assert_eq!(c.renamed, [(d.join("old.jpg"), d.join("renamed.jpg"))]);
        std::fs::remove_file(d.join("new: 1.png")).unwrap();
        let c = gather(&w, |c| !c.vanished.is_empty());
        assert_eq!(c.vanished, [d.join("new: 1.png")]);
    }

    /// macOS finds a file under more spellings than its own, and the list goes by the letters.
    #[test]
    fn a_name_keeps_its_spelling() {
        let d = scratch("spelling").join("d\u{e9}");
        std::fs::create_dir_all(&d).unwrap();
        let w = started(&d, false);
        let (small, big) = (d.join("\u{e9}.jpg"), d.join("\u{c9}.jpg"));
        touch(&small);
        let c = gather(&w, |c| !c.appeared.is_empty());
        assert_eq!(c.appeared, std::slice::from_ref(&small));
        std::fs::rename(&small, &big).unwrap();
        let c = gather(&w, |c| !c.renamed.is_empty());
        assert_eq!(c.renamed, [(small.clone(), big.clone())]);
        assert!(there(&big) && !there(&small) && c.appeared.is_empty());
    }

    #[test]
    fn a_move_into_a_dot_folder_is_a_leaving() {
        let d = scratch("dots");
        std::fs::create_dir_all(d.join(".h")).unwrap();
        std::fs::create_dir_all(d.join("sub")).unwrap();
        for f in ["1.jpg", "2.jpg", ".h/3.jpg", "sub/a.jpg"] {
            touch(&d.join(f));
        }
        let w = started(&d, true);
        std::fs::rename(d.join("1.jpg"), d.join(".h/1.jpg")).unwrap();
        std::fs::rename(d.join("2.jpg"), d.join(".h/2.jpg")).unwrap();
        std::fs::rename(d.join(".h/3.jpg"), d.join("3.jpg")).unwrap();
        std::fs::rename(d.join("sub"), d.join(".sub")).unwrap();
        let c = gather(&w, |c| c.vanished.len() >= 3 && !c.appeared.is_empty());
        for gone in ["1.jpg", "2.jpg", "sub"] {
            assert!(c.vanished.contains(&d.join(gone)), "{c:?}");
        }
        assert!(
            c.appeared == [d.join("3.jpg")] && c.renamed.is_empty(),
            "{c:?}"
        );
    }

    /// One file out and another in at the same moment is no rename: the mark of the first must not go to the second.
    #[test]
    fn two_moves_are_not_taken_for_a_rename() {
        let d = scratch("moves");
        std::fs::create_dir_all(d.join("in")).unwrap();
        touch(&d.join("in/a.jpg"));
        touch(&d.join("b.jpg"));
        let w = started(&d.join("in"), false);
        std::fs::rename(d.join("in/a.jpg"), d.join("a.jpg")).unwrap();
        std::fs::rename(d.join("b.jpg"), d.join("in/b.jpg")).unwrap();
        let c = gather(&w, |c| !c.appeared.is_empty() && !c.vanished.is_empty());
        assert!(c.renamed.is_empty(), "{c:?}");
        assert_eq!(
            (c.appeared, c.vanished),
            (vec![d.join("in/b.jpg")], vec![d.join("in/a.jpg")])
        );
    }

    #[test]
    fn a_burst_of_500_comes_in_a_few_batches() {
        let d = scratch("burst");
        let w = started(&d, false);
        for i in 0..500 {
            touch(&d.join(format!("p{i:03}.jpg")));
        }
        let mut batches = 0;
        let c = gather(&w, |c| {
            batches += 1;
            c.appeared.len() >= 500
        });
        assert!(batches <= 11, "{batches} batches for 500 files");
        let mut list = Playlist::new(std::iter::empty(), 0);
        let a = apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(a.joined.len(), 500);
    }

    #[test]
    fn a_recursive_watch_follows_a_new_subfolder_and_leaves_dot_folders_out() {
        let d = scratch("recursive");
        std::fs::create_dir(d.join("sub")).unwrap();
        let w = started(&d, true);
        for (dir, file) in [("sub", "a.jpg"), ("new", "b.jpg"), (".cache", "c.jpg")] {
            std::fs::create_dir_all(d.join(dir)).unwrap();
            touch(&d.join(dir).join(file));
        }
        touch(&d.join("last.jpg"));
        let want = ["sub/a.jpg", "new/b.jpg", "last.jpg"].map(|n| d.join(n));
        let c = gather(&w, |c| want.iter().all(|p| c.appeared.contains(p)));
        assert!(
            !c.appeared.iter().any(|p| p.starts_with(d.join(".cache"))),
            "{c:?}"
        );
        let outside = scratch("recursive-outside");
        std::fs::rename(d.join("new"), outside.join("new")).unwrap();
        let c = gather(&w, |c| c.vanished.contains(&d.join("new")));
        let mut list = list_of(&d, &["last.jpg", "new/b.jpg", "sub/a.jpg"]);
        apply(&mut list, &c, SortKey::Natural, false, true);
        assert_eq!(
            names(&list),
            ["last.jpg", "a.jpg"],
            "the folder's pictures left"
        );
    }

    /// The events a disk sends when it is taken out, without a disk.
    #[test]
    fn a_disk_taken_out_ends_the_watch_and_another_one_does_not() {
        let told = |path: &str, flags| {
            let real = PathBuf::from("/Volumes/CARD/DCIM");
            let mut w = Watching {
                news: News::new(real.clone(), true),
                real,
                recursive: true,
            };
            w.take(&[Event {
                path: path.into(),
                flags,
                ino: 0,
            }]);
            let c = w.news.batch(Instant::now(), |_| true);
            (c.root_gone, c.overflow)
        };
        assert_eq!(told("/Volumes/CARD", UNMOUNT), (true, false));
        assert_eq!(told("/Volumes/CARD/DCIM", UNMOUNT), (true, false));
        assert_eq!(told("/Volumes/CARD/DCIM/other", UNMOUNT), (false, false));
        assert_eq!(told("/Volumes/CARD 2", UNMOUNT), (false, false));
        assert_eq!(told("/Volumes/CARD", MUST_SCAN), (false, true));
        assert_eq!(told("/Volumes/CARD/DCIM/100", MUST_SCAN), (false, true));
        assert_eq!(told("/Volumes/CARD/music", MUST_SCAN), (false, false));
    }

    #[test]
    fn a_flat_watch_ignores_subfolders_and_says_when_the_folder_goes() {
        let d = scratch("flat");
        let top = d.join("top");
        std::fs::create_dir(&top).unwrap();
        let w = started(&top, false);
        std::fs::create_dir(top.join("sub")).unwrap();
        touch(&top.join("sub/a.jpg"));
        touch(&top.join("b.jpg"));
        let c = gather(&w, |c| !c.appeared.is_empty());
        assert_eq!(c.appeared, [top.join("b.jpg")]);
        std::fs::rename(&top, d.join("moved")).unwrap();
        assert!(gather(&w, |c| c.root_gone).root_gone);
    }
}
