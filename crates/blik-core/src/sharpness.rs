//! Sort a folder by sharpness and mark below the shown picture (T-164, D-253, D-257).
//!
//! shift+o measures every picture of the list once with the assess plugin's sharpness (the variance
//! of the Laplacian on the 512 px area copy, D-252) on a worker thread, never the window's (D-107),
//! and orders the list sharpest first; alt+m then marks every picture less sharp than the shown one,
//! so the owner's eye sets the line instead of a threshold (Luminary's O-4 has none yet).
//!
//! The order and the mark rule work on plain numbers here, so they are tested without a picture; the
//! pass ([`Pass`], `wasm` builds) decodes and measures. Results live in memory for the session,
//! keyed by path, size and mtime (D-253: no disk cache).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The long side the pass decodes at least: the measure copy's 512 px (D-252). A JPEG decodes at the
/// smallest libjpeg-turbo scale that still covers it.
pub const PASS_SIDE: u32 = 512;

/// A file's size and mtime: a measured picture whose stamp changed is measured again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub size: u64,
    pub mtime: Option<SystemTime>,
}

impl Stamp {
    /// The stamp of `path` now, `None` when it cannot be read.
    pub fn of(path: &Path) -> Option<Stamp> {
        let m = std::fs::metadata(path).ok()?;
        Some(Stamp {
            size: m.len(),
            mtime: m.modified().ok(),
        })
    }
}

/// What the session knows: a path's stamp when it was measured and its sharpness, `None` for a file
/// that has no number (a video, a book, a picture that did not decode).
#[derive(Debug, Default)]
pub struct Results {
    map: HashMap<PathBuf, (Stamp, Option<f32>)>,
}

impl Results {
    /// Record a measurement; a number that is not finite counts as none.
    pub fn insert(&mut self, path: PathBuf, stamp: Stamp, sharpness: Option<f32>) {
        self.map
            .insert(path, (stamp, sharpness.filter(|s| s.is_finite())));
    }

    /// The sharpness recorded for `path` (not re-checked against the disk: the pass does that).
    pub fn sharpness(&self, path: &Path) -> Option<f32> {
        self.map.get(path).and_then(|(_, s)| *s)
    }

    /// The paths and stamps already measured, for the pass to skip what did not change.
    pub fn stamps(&self) -> HashMap<PathBuf, Stamp> {
        self.map
            .iter()
            .map(|(p, (stamp, _))| (p.clone(), *stamp))
            .collect()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }
}

/// The sharpest-first order of a list: indices into `values`, which are given in the list's own order
/// (the folder's sort). Measured pictures first, the sharpest first, equal numbers in the list's
/// order; then the pictures without a number (not measured yet, or none to have) in the list's order.
pub fn order(values: &[Option<f32>]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..values.len()).collect();
    // a stable sort keeps the list's order among equals
    idx.sort_by(|&a, &b| match (values[a], values[b]) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    idx
}

/// Where the folder pass stands, for alt+m.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassState {
    /// shift+o has not measured this list.
    None,
    Running {
        done: usize,
        total: usize,
    },
    Done,
}

/// Why alt+m marks nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    NoPass,
    Measuring {
        done: usize,
        total: usize,
    },
    /// The shown picture has no number (a video, a book, a picture that did not decode).
    NoNumber,
}

impl Refusal {
    /// The status line.
    pub fn line(&self) -> String {
        match self {
            Refusal::NoPass => "alt+m: shift+o measures the sharpness first".into(),
            Refusal::Measuring { done, total } => {
                format!("alt+m: measuring {done} / {total}, wait for the pass")
            }
            Refusal::NoNumber => "alt+m: the shown picture has no sharpness".into(),
        }
    }
}

/// Mark-below (D-253): every picture strictly less sharp than the one at `shown`, as indices into
/// `values`. Refused until the pass is done, so a mark never misses a picture measured later.
/// Pictures without a number are never marked.
pub fn below(
    state: PassState,
    values: &[Option<f32>],
    shown: usize,
) -> Result<Vec<usize>, Refusal> {
    match state {
        PassState::None => return Err(Refusal::NoPass),
        PassState::Running { done, total } => return Err(Refusal::Measuring { done, total }),
        PassState::Done => {}
    }
    let line = values
        .get(shown)
        .copied()
        .flatten()
        .ok_or(Refusal::NoNumber)?;
    Ok(values
        .iter()
        .enumerate()
        .filter(|(_, v)| v.is_some_and(|v| v < line))
        .map(|(i, _)| i)
        .collect())
}

/// One file the pass got through.
#[derive(Debug)]
pub struct Landed {
    pub path: PathBuf,
    /// `None` when the file could not be read at all.
    pub stamp: Option<Stamp>,
    /// The number, or why there is none.
    pub sharpness: Result<f32, String>,
    /// Its stamp matched the session's: not measured again, `sharpness` is unused.
    pub skipped: bool,
    /// The read, decode and measure of this file.
    pub ms: f64,
}

#[cfg(feature = "wasm")]
pub use pass::Pass;

#[cfg(feature = "wasm")]
mod pass {
    use super::{Landed, Stamp, PASS_SIDE};
    use crate::plugin::Runtime;
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::mpsc::{channel, Receiver};
    use std::sync::Arc;
    use std::time::Instant;

    /// The folder pass: `workers` threads, each with its own plugin runtime, take the files of `paths`
    /// in order and send each as it lands (D-257: as wide as the thumbnail pool, each holding one
    /// decode). Dropping it (a new list) stops the workers after the file each is on.
    pub struct Pass {
        rx: Receiver<Landed>,
        cancel: Arc<AtomicBool>,
        total: usize,
        done: usize,
    }

    impl Pass {
        /// Start measuring `paths` on `workers` threads (at least one); a path whose stamp equals
        /// `known`'s is skipped. `wake` runs after each file (the window repaints and takes it).
        pub fn start(
            paths: Vec<PathBuf>,
            known: HashMap<PathBuf, Stamp>,
            workers: usize,
            wake: impl Fn() + Send + Sync + 'static,
        ) -> std::io::Result<Pass> {
            let (tx, rx) = channel();
            let cancel = Arc::new(AtomicBool::new(false));
            let total = paths.len();
            let paths = Arc::new(paths);
            let known = Arc::new(known);
            let next = Arc::new(AtomicUsize::new(0));
            let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
            for _ in 0..workers.clamp(1, total.max(1)) {
                let (stop, paths, known, next, wake, tx) = (
                    cancel.clone(),
                    paths.clone(),
                    known.clone(),
                    next.clone(),
                    wake.clone(),
                    tx.clone(),
                );
                std::thread::Builder::new()
                    .name("blik-sharpness".into())
                    .spawn(move || work(&paths, &known, &next, &stop, &tx, &*wake))?;
            }
            Ok(Pass {
                rx,
                cancel,
                total,
                done: 0,
            })
        }

        /// The files landed since the last call.
        pub fn take(&mut self) -> Vec<Landed> {
            let got: Vec<Landed> = self.rx.try_iter().collect();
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

    impl Drop for Pass {
        fn drop(&mut self) {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// One worker: the next file not taken yet, until none is left or the pass is dropped.
    fn work(
        paths: &[PathBuf],
        known: &HashMap<PathBuf, Stamp>,
        next: &AtomicUsize,
        stop: &AtomicBool,
        tx: &std::sync::mpsc::Sender<Landed>,
        wake: &dyn Fn(),
    ) {
        let rt = Runtime::new().map_err(|e| e.to_string());
        loop {
            if stop.load(Ordering::Relaxed) {
                return;
            }
            let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) else {
                return;
            };
            let t = Instant::now();
            let stamp = Stamp::of(path);
            let skipped = stamp.is_some() && known.get(path) == stamp.as_ref();
            let sharpness = match (&rt, stamp, skipped) {
                (_, _, true) => Err("unchanged".into()),
                (_, None, _) => Err("cannot read the file".into()),
                (Err(e), _, _) => Err(e.clone()),
                (Ok(rt), Some(_), false) => measure(rt, path),
            };
            let landed = Landed {
                path: path.clone(),
                stamp,
                sharpness,
                skipped,
                ms: t.elapsed().as_secs_f64() * 1000.0,
            };
            if tx.send(landed).is_err() {
                return;
            }
            wake();
        }
    }

    /// The sharpness of one file: a JPEG at its scaled decode of at least `PASS_SIDE`, anything else
    /// in full (first frame); videos and books have none.
    pub(super) fn measure(rt: &Runtime, path: &Path) -> Result<f32, String> {
        if crate::scan::is_video(path) || crate::archive::is_book_name(path) {
            return Err("not a picture".into());
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let img = match crate::jpeg_thumb::scaled_upright(&bytes, PASS_SIDE) {
            Some(img) => img,
            None => {
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase());
                crate::decode::decode_bytes(ext.as_deref(), &bytes)
                    .map_err(|e| e.to_string())?
                    .frames
                    .into_iter()
                    .next()
                    .ok_or("no frames")?
                    .image
            }
        };
        rt.assess(&img)
            .map(|o| o.value.sharpness)
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_puts_the_sharpest_first_and_the_unmeasured_last_in_list_order() {
        let v = [None, Some(10.0), Some(300.0), None, Some(10.0), Some(50.0)];
        // 300, 50, then the two 10s in list order (1 before 4), then 0 and 3 in list order
        assert_eq!(order(&v), vec![2, 5, 1, 4, 0, 3]);
        assert_eq!(order(&[]), Vec::<usize>::new());
        assert_eq!(order(&[None, None]), vec![0, 1]);
    }

    #[test]
    fn below_marks_strictly_less_sharp_and_refuses_until_done() {
        let v = [
            Some(400.0),
            Some(120.0),
            None,
            Some(80.0),
            Some(120.0),
            Some(5.0),
        ];
        assert_eq!(
            below(PassState::Done, &v, 1),
            Ok(vec![3, 5]),
            "120 itself is kept"
        );
        assert_eq!(below(PassState::Done, &v, 0), Ok(vec![1, 3, 4, 5]));
        assert_eq!(below(PassState::Done, &v, 5), Ok(vec![]));
        assert_eq!(below(PassState::Done, &v, 2), Err(Refusal::NoNumber));
        assert_eq!(below(PassState::None, &v, 1), Err(Refusal::NoPass));
        let running = PassState::Running { done: 3, total: 6 };
        let refused = below(running, &v, 1).unwrap_err();
        assert_eq!(refused, Refusal::Measuring { done: 3, total: 6 });
        assert_eq!(refused.line(), "alt+m: measuring 3 / 6, wait for the pass");
        assert_eq!(below(PassState::Done, &v, 99), Err(Refusal::NoNumber));
    }

    #[test]
    fn results_drop_numbers_that_are_not_finite() {
        let mut r = Results::default();
        let stamp = Stamp {
            size: 1,
            mtime: None,
        };
        r.insert("a".into(), stamp, Some(f32::NAN));
        r.insert("b".into(), stamp, Some(7.0));
        assert_eq!(r.sharpness(Path::new("a")), None);
        assert_eq!(r.sharpness(Path::new("b")), Some(7.0));
        assert_eq!(r.stamps().len(), 2);
    }

    #[cfg(feature = "wasm")]
    #[test]
    fn the_pass_measures_sharp_above_blurred_and_skips_what_it_knows() {
        use image::{GrayImage, Luma};
        let dir = std::env::temp_dir().join(format!("blik-sharpness-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let board = GrayImage::from_fn(1200, 900, |x, y| {
            Luma([if (x / 16 + y / 16) % 2 == 0 { 40 } else { 220 }])
        });
        let soft = image::imageops::blur(&board, 3.0);
        let paths = [
            dir.join("sharp.png"),
            dir.join("soft.png"),
            dir.join("sharp.jpg"),
            dir.join("soft.jpg"),
        ];
        board.save(&paths[0]).unwrap();
        soft.save(&paths[1]).unwrap();
        board.save(&paths[2]).unwrap();
        soft.save(&paths[3]).unwrap();
        let run = |known| {
            let mut pass = Pass::start(paths.to_vec(), known, 3, || {}).unwrap();
            let mut got = Vec::new();
            let t = std::time::Instant::now();
            while !pass.finished() && t.elapsed().as_secs() < 30 {
                got.extend(pass.take());
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            got.extend(pass.take());
            // the workers land in any order
            got.sort_by_key(|l: &Landed| paths.iter().position(|p| *p == l.path));
            got
        };
        let got = run(HashMap::new());
        assert_eq!(got.len(), 4);
        let n: Vec<f32> = got.iter().map(|l| *l.sharpness.as_ref().unwrap()).collect();
        assert!(n[0] > 10.0 * n[1], "PNG sharp {} soft {}", n[0], n[1]);
        assert!(n[2] > 10.0 * n[3], "JPEG sharp {} soft {}", n[2], n[3]);
        // the JPEG went through the 1/2 scale (1200 px wide, 600 covers 512) and still reads alike
        assert!(
            crate::jpeg_thumb::scaled_upright(&std::fs::read(&paths[2]).unwrap(), 512).is_some()
        );
        let mut known = Results::default();
        for l in &got {
            known.insert(l.path.clone(), l.stamp.unwrap(), l.sharpness.clone().ok());
        }
        let again = run(known.stamps());
        assert!(again.iter().all(|l| l.skipped), "{again:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
