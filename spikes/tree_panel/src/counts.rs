//! Background per-folder image counts for the S6 spike. THROWAWAY.
//!
//! Same shape as blik-core's thumbnail pool: workers block on a condvar until the WANTED set changes
//! (the anti-spin gate), one `read_dir` per folder, results in a session cache, `wake()` (= repaint) after
//! each. The UI passes the visible folder rows each frame; an unchanged set is a no-op, so a still tree
//! costs 0 wakeups.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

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

pub struct Counter {
    shared: Arc<Shared>,
    workers: Vec<JoinHandle<()>>,
}

impl Counter {
    pub fn new(wake: impl Fn() + Send + Clone + 'static, workers: usize) -> Self {
        let shared = Arc::new(Shared {
            want: Mutex::new(Want::default()),
            done: Mutex::new(HashMap::new()),
            cv: Condvar::new(),
        });
        let mut hs = Vec::new();
        for i in 0..workers.max(1) {
            let sh = Arc::clone(&shared);
            let wk = wake.clone();
            hs.push(
                std::thread::Builder::new()
                    .name(format!("count-{i}"))
                    .spawn(move || worker_loop(sh, wk))
                    .expect("spawn count worker"),
            );
        }
        Counter {
            shared,
            workers: hs,
        }
    }

    /// The folders the UI currently shows (in view order). No-op unless the list changed.
    pub fn set_want(&self, dirs: Vec<PathBuf>) {
        let mut w = self.shared.want.lock().unwrap();
        if w.order == dirs {
            return; // anti-spin gate: unchanged window, no wake
        }
        w.wanted = dirs.iter().cloned().collect();
        w.queue.clear();
        w.queue.extend(dirs.iter().cloned());
        w.order = dirs;
        drop(w);
        self.shared.cv.notify_all();
    }

    pub fn get(&self, dir: &Path) -> Option<Result<Count, String>> {
        self.shared.done.lock().unwrap().get(dir).cloned()
    }

    /// (done, queued) for DIAG.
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
        for h in self.workers.drain(..) {
            let _ = h.join();
        }
    }
}

fn worker_loop(sh: Arc<Shared>, wake: impl Fn()) {
    loop {
        let dir = {
            let mut w = sh.want.lock().unwrap();
            loop {
                if w.stop {
                    return;
                }
                match w.queue.pop_front() {
                    Some(d) => {
                        if !w.wanted.contains(&d) {
                            continue; // scrolled away before we got to it
                        }
                        break d;
                    }
                    None => w = sh.cv.wait(w).unwrap(),
                }
            }
        };
        if sh.done.lock().unwrap().contains_key(&dir) {
            continue; // another worker (or an earlier window) already counted it
        }
        let result = count_dir(&dir);
        sh.done.lock().unwrap().insert(dir, result);
        wake();
    }
}

/// One `read_dir`: image files by extension + subdirectories, by d_type (no stat).
pub fn count_dir(dir: &Path) -> Result<Count, String> {
    const IMG_EXTS: &[&str] = &[
        "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "svg", "svgz", "heic", "heif",
        "hif", "avif",
    ];
    let rd = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut c = Count::default();
    for e in rd.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            c.dirs += 1;
        } else if ft.is_file() {
            let name = e.file_name();
            let is_img = Path::new(&name)
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| IMG_EXTS.contains(&s.to_ascii_lowercase().as_str()))
                .unwrap_or(false);
            if is_img {
                c.images += 1;
            }
        }
    }
    Ok(c)
}
