//! Background per-folder image counts for the tree panel (`[tree] counts`; DESIGN sec 5 "lazy image
//! COUNTS on visible rows"). Same shape as the thumbnail pool: workers block on a condvar until the WANTED
//! set changes (the anti-spin gate that holds D-010's ~0% idle), one `read_dir` per folder, results in a
//! session cache, `wake()` (= repaint) after each. The panel passes the VISIBLE folder rows each frame; an
//! unchanged list is a no-op, so a still tree costs zero wakeups. Never counts an other-filesystem row
//! (the caller filters them) and never walks: one flat readdir per folder, d_type only, no stat.
#![allow(
    let_underscore_drop,
    reason = "T-112: each `let _ =` here drops a value with a destructor (often an error) and is reviewed there"
)]

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

use crate::scan::is_image;

/// What one folder holds directly: image files (by extension) and subdirectories.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub images: u32,
    pub dirs: u32,
}

#[derive(Default)]
struct Want {
    queue: VecDeque<PathBuf>,
    wanted: HashSet<PathBuf>,
    order: Vec<PathBuf>,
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

    /// The folders the panel currently shows, in view order. A no-op unless the list changed (the
    /// anti-spin gate); already-counted folders are skipped by the workers.
    pub fn set_want(&self, dirs: Vec<PathBuf>) {
        let mut w = self.shared.want.lock().unwrap();
        if w.order == dirs {
            return;
        }
        w.wanted = dirs.iter().cloned().collect();
        w.queue.clear();
        w.queue.extend(dirs.iter().cloned());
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
        self.shared.done.lock().unwrap().remove(dir);
        self.shared.want.lock().unwrap().order.clear();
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
            let _ = handle.join();
        }
    }
}

fn worker_loop(shared: Arc<Shared>, wake: impl Fn()) {
    loop {
        let dir = {
            let mut w = shared.want.lock().unwrap();
            loop {
                if w.stop {
                    return;
                }
                match w.queue.pop_front() {
                    Some(dir) => {
                        if !w.wanted.contains(&dir) {
                            continue; // scrolled away before a worker reached it
                        }
                        break dir;
                    }
                    None => w = shared.cv.wait(w).unwrap(),
                }
            }
        };
        if shared.done.lock().unwrap().contains_key(&dir) {
            continue; // another worker (or an earlier window) already counted it
        }
        let result = count_dir(&dir);
        shared.done.lock().unwrap().insert(dir, result);
        wake();
    }
}

/// One `read_dir`: image files by extension + subdirectories, by d_type (no stat per entry).
pub fn count_dir(dir: &Path) -> Result<Count, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut count = Count::default();
    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            count.dirs += 1;
        } else if file_type.is_file() && is_image(Path::new(&entry.file_name())) {
            count.images += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("blik-counts-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.jpg"), b"").unwrap();
        std::fs::write(dir.join("b.PNG"), b"").unwrap();
        std::fs::write(dir.join("notes.txt"), b"").unwrap();
        dir
    }

    #[test]
    fn count_dir_counts_images_by_extension_and_subdirs() {
        let dir = scratch("direct");
        assert_eq!(count_dir(&dir), Ok(Count { images: 2, dirs: 1 }));
        assert!(count_dir(&dir.join("nope")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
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
        counter.set_want(vec![dir.clone(), dir.join("sub")]);
        let deadline = Instant::now() + Duration::from_secs(5);
        while counter.get(&dir).is_none() || counter.get(&dir.join("sub")).is_none() {
            assert!(Instant::now() < deadline, "counts never landed");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(counter.get(&dir), Some(Ok(Count { images: 2, dirs: 1 })));
        assert_eq!(
            counter.get(&dir.join("sub")),
            Some(Ok(Count { images: 0, dirs: 0 }))
        );
        assert_eq!(
            wakes.load(Ordering::SeqCst),
            2,
            "one wake per counted folder"
        );
        // the same window again: no wake, no work
        counter.set_want(vec![dir.clone(), dir.join("sub")]);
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
        counter.set_want(vec![dir.clone()]);
        let deadline = Instant::now() + Duration::from_secs(5);
        while counter.get(&dir).is_none() {
            assert!(Instant::now() < deadline, "re-count never landed");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(counter.get(&dir), Some(Ok(Count { images: 3, dirs: 1 })));
        drop(counter);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
