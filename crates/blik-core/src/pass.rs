//! One small thing read from each of many files on worker threads (the capture times, the sizes), so a folder
//! on a slow mount never holds the window thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};

/// What the pass got from one file.
#[derive(Debug)]
pub struct Read<T> {
    pub path: PathBuf,
    pub got: T,
}

/// How many passes of one name read at the same time, those dropped in the middle of a file included. A few, so a server
/// that does not answer holds up its own files and not those of the next folder.
const AT_ONCE: usize = 4;

/// The places of all passes of one name. A pass that was dropped ends after the file each of its threads is on, and that
/// can take long (a video asks ffprobe): without a bound, scrolling through such a folder added threads and programs
/// with every row (T-639).
#[derive(Default)]
struct Lane {
    places: Mutex<Places>,
    free: Condvar,
}

#[derive(Default)]
struct Places {
    busy: usize,
    waiting: usize,
}

impl Lane {
    fn of(name: &str) -> Arc<Lane> {
        static ALL: Mutex<Option<HashMap<String, Arc<Lane>>>> = Mutex::new(None);
        let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
        let all = all.get_or_insert_default();
        all.entry(name.to_string()).or_default().clone()
    }

    fn places(&self) -> std::sync::MutexGuard<'_, Places> {
        self.places.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `f` once fewer than `most` are at work, or `None` when the pass was dropped before that.
    fn when_free<T>(&self, most: usize, stop: &AtomicBool, f: impl FnOnce() -> T) -> Option<T> {
        let mut places = self.places();
        places.waiting += 1;
        let full = |p: &mut Places| p.busy >= most && !stop.load(Ordering::Relaxed);
        let mut places =
            (self.free.wait_while(places, full)).unwrap_or_else(PoisonError::into_inner);
        places.waiting -= 1;
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        places.busy += 1;
        drop(places);
        let got = f();
        self.places().busy -= 1;
        self.free.notify_one();
        Some(got)
    }

    /// Those that wait look again whether their pass is still wanted.
    fn wake_all(&self) {
        drop(self.places());
        self.free.notify_all();
    }
}

/// The pass: `workers` threads read the files of `paths` in order and send each as it is read. Dropping it
/// (a new list) stops the workers after the file each is on.
pub struct Pass<T> {
    rx: Receiver<Read<T>>,
    cancel: Arc<AtomicBool>,
    lane: Arc<Lane>,
    total: usize,
    done: usize,
}

impl<T: Default + Send + 'static> Pass<T> {
    /// Start `read` over `paths` on `workers` threads (at least one) named `name`. `wake` runs after each file.
    pub fn start(
        name: &str,
        paths: Vec<PathBuf>,
        workers: usize,
        read: impl Fn(&Path) -> T + Clone + Send + 'static,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Pass<T>> {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let total = paths.len();
        let paths = Arc::new(paths);
        let next = Arc::new(AtomicUsize::new(0));
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        let lane = Lane::of(name);
        for _ in 0..workers.clamp(1, total.max(1)) {
            let (lane, most) = (lane.clone(), workers.max(1) * AT_ONCE);
            let (read, stop, paths, next, wake, tx) = (
                read.clone(),
                cancel.clone(),
                paths.clone(),
                next.clone(),
                wake.clone(),
                tx.clone(),
            );
            std::thread::Builder::new()
                .name(name.into())
                .spawn(move || {
                    let read = |p: &Path| lane.when_free(most, &stop, || one(&read, p));
                    work(&paths, read, &next, &stop, &tx, &*wake)
                })?;
        }
        Ok(Pass {
            rx,
            cancel,
            lane,
            total,
            done: 0,
        })
    }

    /// The files read since the last call.
    pub fn take(&mut self) -> Vec<Read<T>> {
        let got: Vec<Read<T>> = self.rx.try_iter().collect();
        self.done += got.len();
        got
    }

    pub fn done(&self) -> usize {
        self.done
    }

    pub fn total(&self) -> usize {
        self.total
    }

    pub fn finished(&self) -> bool {
        self.done >= self.total
    }
}

impl<T> Drop for Pass<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.lane.wake_all();
    }
}

/// A reader that crashes on a file has read nothing of it, and the pass goes on (T-573).
fn one<T: Default>(read: impl Fn(&Path) -> T, path: &Path) -> T {
    crate::decode::guarded(|| Ok(read(path))).unwrap_or_default()
}

/// `read` gives nothing once the pass was dropped.
fn work<T>(
    paths: &[PathBuf],
    read: impl Fn(&Path) -> Option<T>,
    next: &AtomicUsize,
    stop: &AtomicBool,
    tx: &Sender<Read<T>>,
    wake: &dyn Fn(),
) {
    while !stop.load(Ordering::Relaxed) {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some(path) = paths.get(i) else {
            return;
        };
        let Some(got) = read(path) else {
            return;
        };
        let path = path.clone();
        if tx.send(Read { path, got }).is_err() {
            return;
        }
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-573: a reader that crashes costs its own file; with one worker the next one is still read.
    #[test]
    fn a_crash_on_one_file_leaves_the_others() {
        let paths: Vec<PathBuf> = ["a", "bad", "c"].iter().map(PathBuf::from).collect();
        let read = |p: &Path| {
            assert!(p != Path::new("bad"), "planted");
            7u8
        };
        let mut pass = Pass::start("blik-test-crash", paths, 1, read, || {}).unwrap();
        let mut got = Vec::new();
        crate::testutil::poll_some(|| {
            got.extend(pass.take().into_iter().map(|r| r.got));
            pass.finished().then_some(())
        })
        .expect("the pass ends");
        assert_eq!(got, [7, 0, 7]);
    }

    /// auditer 4afd5438 (T-639): every dropped pass left its threads behind for as long as their file took.
    #[test]
    fn passes_that_were_dropped_do_not_pile_up() {
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        // each thread of a pass holds one of these for as long as it lives
        let alive = Arc::new(());
        let start = || {
            let (gate, alive) = (gate.clone(), alive.clone());
            let read = move |_: &Path| {
                let _ = &alive;
                let open = gate.0.lock().unwrap();
                drop(gate.1.wait_while(open, |open| !*open).unwrap());
                1u8
            };
            Pass::start("blik-test-lane", vec!["a".into()], 1, read, || {}).unwrap()
        };
        let lane = Lane::of("blik-test-lane");
        let at = |n: usize| {
            let there = || {
                let p = lane.places();
                (p.busy + p.waiting == n).then_some(p.busy)
            };
            crate::testutil::poll_some(there).expect("each thread is at its file")
        };
        let many: Vec<_> = (0..AT_ONCE + 20).map(|_| start()).collect();
        assert_eq!(at(AT_ONCE + 20), AT_ONCE, "the others wait");
        drop(many);
        let few = || (Arc::strong_count(&alive) == AT_ONCE + 1).then_some(());
        crate::testutil::poll_some(few).expect("the threads that waited are gone");
        assert_eq!(
            at(AT_ONCE),
            AT_ONCE,
            "a file that was begun is read to its end"
        );
        let mut last = start();
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        crate::testutil::poll_some(|| last.take().pop().map(|r| r.got)).expect("its turn comes");
        assert_eq!(at(0), 0);
    }
}
