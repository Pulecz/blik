//! One small thing read from each of many files on worker threads (the capture times, the sizes), so a folder
//! on a slow mount never holds the window thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// What the pass got from one file.
#[derive(Debug)]
pub struct Read<T> {
    pub path: PathBuf,
    pub got: T,
}

/// The pass: `workers` threads read the files of `paths` in order and send each as it is read. Dropping it
/// (a new list) stops the workers after the file each is on.
pub struct Pass<T> {
    rx: Receiver<Read<T>>,
    cancel: Arc<AtomicBool>,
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
        for _ in 0..workers.clamp(1, total.max(1)) {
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
                .spawn(move || work(&paths, read, &next, &stop, &tx, &*wake))?;
        }
        Ok(Pass {
            rx,
            cancel,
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
    }
}

fn work<T: Default>(
    paths: &[PathBuf],
    read: impl Fn(&Path) -> T,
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
        // a reader that crashes on a file has read nothing of it, and the pass goes on (T-573)
        let got = crate::decode::guarded(|| Ok(read(path))).unwrap_or_default();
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
}
