//! Background per-folder image counts for the tree panel (`[tree] counts`; DESIGN sec 5 "lazy image
//! COUNTS on visible rows"). Same shape as the thumbnail pool: workers block on a condvar until the WANTED
//! set changes (the anti-spin gate that holds D-010's ~0% idle), one `read_dir` per folder, results in a
//! session cache, `wake()` (= repaint) after each. The panel passes the VISIBLE folder rows each frame; an
//! unchanged list is a no-op, so a still tree costs zero wakeups. Never counts an other-filesystem row
//! (the caller filters them): one flat readdir per folder, d_type only, no stat.
//!
//! `[tree] count_below` (T-515, D-420, off by default) is the one walk: for a folder without pictures of its own
//! that is asked for with it, every folder below is read, a mount never. One walk at a time, so the other worker
//! always has the rows on screen; a walk whose folder is no longer asked for stops at the next folder.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::scan::{drop_paired_raws, is_listed};

/// What one folder holds directly: the files a list of it would have (by extension) and subdirectories.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub images: u32,
    pub dirs: u32,
    /// Of `dirs`, those that start with a dot.
    pub dot_dirs: u32,
    /// Links that are no picture by name: each may lead to a folder, which only a `stat` would tell.
    pub links: u32,
    /// The pictures in all folders below, once a walk told it.
    pub below: Option<u32>,
}

impl Count {
    /// Whether a branch could open here: false only when there is surely nothing in it.
    pub fn may_open(&self, hidden: bool) -> bool {
        self.links > 0 || self.dirs > if hidden { 0 } else { self.dot_dirs }
    }

    fn wants_walk(&self) -> bool {
        self.images == 0 && self.dirs > 0 && self.below.is_none()
    }
}

#[derive(Default)]
struct Want {
    queue: VecDeque<PathBuf>,
    /// Folders to walk, once their own count said that there is something below and nothing in them.
    walks: VecDeque<PathBuf>,
    walking: bool,
    /// Each folder on screen, and whether what lies below it is wanted.
    wanted: HashMap<PathBuf, bool>,
    order: Vec<(PathBuf, bool)>,
    /// Counted before their files changed ([`Counter::recount`]).
    stale: HashSet<PathBuf>,
    stop: bool,
}

struct Shared {
    want: Mutex<Want>,
    done: Mutex<HashMap<PathBuf, Result<Count, String>>>,
    cv: Condvar,
}

/// A handle to the counting pool. Dropping it stops and joins every worker.
pub struct Counter {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl Counter {
    /// Spawn `workers` counting threads (clamped to at least 1). `wake` is called after each folder is
    /// counted - a front-end passes a repaint request.
    pub fn new(wake: impl Fn() + Send + Clone + 'static, workers: usize) -> Self {
        let shared = Arc::new(Shared {
            want: Mutex::new(Want::default()),
            done: Mutex::new(HashMap::new()),
            cv: Condvar::new(),
        });
        let n = workers.max(1);
        let mut handles = Vec::with_capacity(n);
        for i in 0..n {
            let worker_shared = Arc::clone(&shared);
            let worker_wake = wake.clone();
            let handle = std::thread::Builder::new()
                .name(format!("blik-count-{i}"))
                .spawn(move || worker_loop(worker_shared, worker_wake))
                .expect("spawn blik-count thread");
            handles.push(handle);
        }
        Counter {
            shared,
            workers: handles,
        }
    }

    /// The folders the panel currently shows, in view order, each with whether the pictures below it are
    /// wanted too. A no-op unless the list changed (the anti-spin gate); already-counted folders are
    /// skipped by the workers.
    pub fn set_want(&self, dirs: Vec<(PathBuf, bool)>) {
        let mut w = self.shared.want.lock().unwrap();
        if w.order == dirs {
            return;
        }
        w.wanted = dirs.iter().cloned().collect();
        w.queue.clear();
        w.queue.extend(dirs.iter().map(|(d, _)| d.clone()));
        w.walks.clear();
        w.order = dirs;
        drop(w);
        self.shared.cv.notify_all();
    }

    /// The count for `dir` if it landed: `None` = not counted yet (or never wanted).
    pub fn get(&self, dir: &Path) -> Option<Result<Count, String>> {
        self.shared.done.lock().unwrap().get(dir).cloned()
    }

    /// Forget `dir`'s count so the next `set_want` that includes it re-counts (a cull moved files, a
    /// folder was created). Clears the want order too, so the panel's next call is not gated away.
    pub fn forget(&self, dir: &Path) {
        let mut done = self.shared.done.lock().unwrap();
        done.remove(dir);
        for above in dir.ancestors().skip(1) {
            if let Some(Ok(c)) = done.get_mut(above) {
                c.below = None;
            }
        }
        drop(done);
        self.shared.want.lock().unwrap().order.clear();
    }

    /// Count `dir` again (a file came or went), its number from before standing until then. A folder nobody
    /// asked for has none and stays that way.
    pub fn recount(&self, dir: &Path) {
        let mut done = self.shared.done.lock().unwrap();
        for above in dir.ancestors().skip(1) {
            if let Some(Ok(c)) = done.get_mut(above) {
                c.below = None;
            }
        }
        let known = done.contains_key(dir);
        drop(done);
        let mut w = self.shared.want.lock().unwrap();
        // on screen without a number: a worker may be reading it just now
        if known || w.wanted.contains_key(dir) {
            w.stale.insert(dir.to_path_buf());
        }
        w.order.clear();
    }

    /// `(counted, queued)` for `--verbose` diagnostics.
    pub fn stats(&self) -> (usize, usize) {
        let done = self.shared.done.lock().unwrap().len();
        let queued = self.shared.want.lock().unwrap().queue.len();
        (done, queued)
    }
}

impl Drop for Counter {
    fn drop(&mut self) {
        self.shared.want.lock().unwrap().stop = true;
        self.shared.cv.notify_all();
        for handle in self.workers.drain(..) {
            crate::besteffort::join(handle, "counts");
        }
    }
}

enum Job {
    Count(PathBuf),
    Walk(PathBuf),
}

fn next_job(shared: &Shared) -> Option<Job> {
    let mut w = shared.want.lock().unwrap();
    loop {
        if w.stop {
            return None;
        }
        // scrolled away before a worker reached it: skipped
        while let Some(dir) = w.queue.pop_front() {
            if w.wanted.contains_key(&dir) {
                return Some(Job::Count(dir));
            }
        }
        while !w.walking {
            let Some(dir) = w.walks.pop_front() else {
                break;
            };
            if w.wanted.get(&dir) == Some(&true) {
                w.walking = true;
                return Some(Job::Walk(dir));
            }
        }
        w = shared.cv.wait(w).unwrap();
    }
}

fn worker_loop(shared: Arc<Shared>, wake: impl Fn()) {
    while let Some(job) = next_job(&shared) {
        match job {
            Job::Count(dir) => {
                // another worker (or an earlier window) may have counted it
                let stale = shared.want.lock().unwrap().stale.remove(&dir);
                let known = shared.done.lock().unwrap().get(&dir).cloned();
                let known = known.filter(|_| !stale);
                let (result, new) = match known {
                    Some(k) => (k, false),
                    None => (count_dir(&dir), true),
                };
                if new {
                    let mut done = shared.done.lock().unwrap();
                    done.insert(dir.clone(), result.clone());
                }
                if result.is_ok_and(|c| c.wants_walk()) {
                    let mut w = shared.want.lock().unwrap();
                    if w.wanted.get(&dir) == Some(&true) {
                        w.walks.push_back(dir);
                        drop(w);
                        shared.cv.notify_all();
                    }
                }
                if new {
                    wake();
                }
            }
            Job::Walk(dir) => {
                // the mounts of now, by their own names; one that comes while it walks is asked for by folder (T-583)
                let mounts = crate::tree::mount_points();
                let top = dir.canonicalize().unwrap_or_else(|_| dir.clone());
                let mount = |d: &Path| mounts.contains(d) || crate::os::is_mount(d);
                let below = count_below(&top, mount, FOLDERS_MOST, || {
                    let w = shared.want.lock().unwrap();
                    !w.stop && w.wanted.get(&dir) == Some(&true)
                });
                shared.want.lock().unwrap().walking = false;
                shared.cv.notify_all();
                let Some(n) = below else {
                    continue; // asked again when it is on screen again
                };
                if let Some(Ok(c)) = shared.done.lock().unwrap().get_mut(&dir) {
                    c.below = Some(n);
                }
                wake();
            }
        }
    }
}

/// One `read_dir` by d_type (no stat per entry): what opening `dir` would list, a RAW beside its picture once,
/// and the subdirectories with their names.
fn read(dir: &Path) -> std::io::Result<(Count, Vec<PathBuf>)> {
    let (mut count, mut files, mut dirs) = (Count::default(), Vec::new(), Vec::new());
    for entry in std::fs::read_dir(dir)?.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let name = PathBuf::from(entry.file_name());
        if file_type.is_dir() {
            dirs.push(name);
        } else if !is_listed(&name) {
            count.links += u32::from(file_type.is_symlink());
        } else if file_type.is_file() {
            files.push(name);
        }
    }
    if files.iter().any(|f| crate::raw::is_raw_path(f)) {
        drop_paired_raws(&mut files);
    }
    let many = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    count.images = many(files.len());
    count.dirs = many(dirs.len());
    count.dot_dirs = many(dirs.iter().filter(|d| is_dot(d)).count());
    Ok((count, dirs))
}

fn is_dot(name: &Path) -> bool {
    name.as_os_str().as_encoded_bytes().starts_with(b".")
}

/// What `dir` holds directly.
pub fn count_dir(dir: &Path) -> Result<Count, String> {
    read(dir).map(|r| r.0).map_err(|e| e.to_string())
}

/// The folders one count goes through: a drive has fewer, a file system that makes them up has no end (T-566).
const FOLDERS_MOST: usize = 1_000_000;

/// The pictures in every folder below `dir`, those opening it with its subfolders would add: no link followed,
/// no mount and no dot-folder entered, a folder that cannot be read left out. `None` when `go_on` said no, asked
/// once a folder, and when there are more than `most`.
fn count_below(
    dir: &Path,
    mount: impl Fn(&Path) -> bool,
    most: usize,
    go_on: impl Fn() -> bool,
) -> Option<u32> {
    let (mut images, mut left, mut seen) = (0u32, vec![dir.to_path_buf()], 0usize);
    while let Some(at) = left.pop() {
        if !go_on() {
            return None;
        }
        let Ok((count, dirs)) = read(&at) else {
            continue;
        };
        if at != dir {
            images = images.saturating_add(count.images);
        }
        let below = dirs.iter().filter(|d| !is_dot(d)).map(|d| at.join(d));
        left.extend(below.filter(|d| !mount(d)));
        seen += 1;
        if seen + left.len() > most {
            return None;
        }
    }
    Some(images)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    fn count(images: u32, dirs: u32) -> Count {
        Count {
            images,
            dirs,
            ..Count::default()
        }
    }

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("blik-counts-{}-{tag}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.jpg"), b"").unwrap();
        std::fs::write(dir.join("b.PNG"), b"").unwrap();
        std::fs::write(dir.join("notes.txt"), b"").unwrap();
        dir
    }

    #[test]
    fn count_dir_counts_images_by_extension_and_subdirs() {
        let dir = scratch("direct");
        assert_eq!(count_dir(&dir), Ok(count(2, 1)));
        assert!(count_dir(&dir.join("nope")).is_err());
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn pool_counts_wanted_dirs_wakes_and_gates_unchanged_windows() {
        let dir = scratch("pool");
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = {
            let wakes = Arc::clone(&wakes);
            Counter::new(
                move || {
                    wakes.fetch_add(1, Ordering::SeqCst);
                },
                2,
            )
        };
        counter.set_want(vec![(dir.clone(), false), (dir.join("sub"), false)]);
        let deadline = Instant::now() + crate::testutil::PATIENCE;
        while counter.get(&dir).is_none() || counter.get(&dir.join("sub")).is_none() {
            assert!(Instant::now() < deadline, "counts never landed");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(counter.get(&dir), Some(Ok(count(2, 1))));
        assert_eq!(counter.get(&dir.join("sub")), Some(Ok(count(0, 0))));
        // the wake follows its count
        crate::testutil::poll_some(|| (wakes.load(Ordering::SeqCst) >= 2).then_some(()))
            .expect("both wakes");
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            2,
            "one wake per counted folder"
        );
        // the same window again: no wake, no work
        counter.set_want(vec![(dir.clone(), false), (dir.join("sub"), false)]);
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            2,
            "unchanged window is a no-op"
        );
        // forget + re-want re-counts after the folder changed
        std::fs::write(dir.join("c.gif"), b"").unwrap();
        counter.forget(&dir);
        assert_eq!(counter.get(&dir), None);
        counter.set_want(vec![(dir.clone(), false)]);
        let deadline = Instant::now() + crate::testutil::PATIENCE;
        while counter.get(&dir).is_none() {
            assert!(Instant::now() < deadline, "re-count never landed");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(counter.get(&dir), Some(Ok(count(3, 1))));
        // recount: the old number stands until the new one is there
        std::fs::write(dir.join("d.gif"), b"").unwrap();
        counter.recount(&dir);
        assert_eq!(counter.get(&dir), Some(Ok(count(3, 1))));
        counter.set_want(vec![(dir.clone(), false)]);
        let deadline = Instant::now() + crate::testutil::PATIENCE;
        while counter.get(&dir) != Some(Ok(count(4, 1))) {
            assert!(Instant::now() < deadline, "recount never landed");
            std::thread::sleep(Duration::from_millis(5));
        }
        // a folder nobody looks at stays without one
        counter.recount(&dir.join("sub"));
        assert_eq!(counter.get(&dir.join("sub")), Some(Ok(count(0, 0))));
        assert_eq!(counter.get(&dir.join("never")), None);
        drop(counter);
        crate::testutil::remove_tree(&dir);
    }

    /// With no zeros drawn, a folder without a number says that nothing is in it.
    #[test]
    fn the_number_is_what_opening_the_folder_lists() {
        let dir = scratch("listed");
        for f in ["a.cr2", "alone.nef", "alone.dng", "clip.mp4"] {
            std::fs::write(dir.join(f), b"").unwrap();
        }
        let listed = crate::scan::scan_dir(&dir).len() as u32;
        assert_eq!(count_dir(&dir).unwrap().images, listed);
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn a_link_or_a_dot_folder_decides_whether_a_branch_opens() {
        let dir = scratch("open");
        assert!(count_dir(&dir).unwrap().may_open(false));
        let sub = dir.join("sub");
        assert!(!count_dir(&sub).unwrap().may_open(true));
        std::fs::create_dir(sub.join(".dot")).unwrap();
        let c = count_dir(&sub).unwrap();
        assert!(!c.may_open(false) && c.may_open(true));
        std::os::unix::fs::symlink(&dir, sub.join("up")).unwrap();
        assert!(count_dir(&sub).unwrap().may_open(false));
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn a_walk_counts_every_folder_below_but_no_mount_and_no_link() {
        let dir = scratch("below");
        let top = dir.join("sub");
        for (sub, files) in [
            ("a", 2),
            ("a/deep", 3),
            ("b", 1),
            ("disk", 9),
            (".thumbs", 4),
        ] {
            std::fs::create_dir_all(top.join(sub)).unwrap();
            for n in 0..files {
                std::fs::write(top.join(sub).join(format!("{n}.jpg")), b"").unwrap();
            }
        }
        std::os::unix::fs::symlink(&dir, top.join("up")).unwrap();
        let mount = |d: &Path| d == top.join("disk");
        assert_eq!(count_below(&top, mount, 9, || true), Some(6));
        assert_eq!(count_below(&top, |_| false, 9, || true), Some(15));
        assert_eq!(count_below(&top, mount, 9, || false), None);
        let few = count_below(&top, mount, 2, || true);
        assert_eq!(few, None, "more folders than it goes through");

        let counter = Counter::new(|| {}, 2);
        let landed = |dir: &Path, whole: bool| {
            let deadline = Instant::now() + crate::testutil::PATIENCE;
            loop {
                let got = counter.get(dir);
                match got {
                    Some(Ok(c)) if !whole || c.below.is_some() => return c,
                    _ => assert!(Instant::now() < deadline, "never landed: {got:?}"),
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        // not asked for: the folder's own readdir and no more
        counter.set_want(vec![(top.clone(), false)]);
        assert_eq!(landed(&top, false).below, None);
        assert!(counter.shared.want.lock().unwrap().walks.is_empty());
        // asked for; one with pictures of its own is not walked
        counter.set_want(vec![(top.clone(), true), (dir.clone(), true)]);
        assert_eq!(landed(&top, true).below, Some(15));
        assert_eq!(landed(&dir, false).below, None);
        // a folder below changed: what lies above it is counted anew
        std::fs::write(top.join("b/new.jpg"), b"").unwrap();
        counter.forget(&top.join("b"));
        counter.set_want(vec![(top.clone(), true)]);
        assert_eq!(landed(&top, true).below, Some(16));
        drop(counter);
        crate::testutil::remove_tree(&dir);
    }
}
