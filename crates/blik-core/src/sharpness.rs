//! Sort a folder by sharpness and mark below the shown picture (T-164, D-253, D-257).
//!
//! shift+o measures every picture of the list once with the assess plugin's sharpness (the variance
//! of the Laplacian on the 512 px area copy, D-252) on a worker thread, never the window's (D-107),
//! and orders the list sharpest first; alt+m then marks every picture less sharp than the shown one,
//! so the owner's eye sets the line instead of a threshold (Luminary's O-4 has none yet). alt+d
//! (T-101, D-271) marks every picture of a near-duplicate group but its sharpest, the groups from
//! blik-dhash-v1's arithmetic on the same decode (`dupes::dhash`, joined by `dupes::near_groups`).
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

/// One picture's numbers: its sharpness and the dHash of the same decode, `None` for a file that has
/// none (a video, a book, a picture that did not decode); the screenshot verdict (T-200, T-102's
/// rule) and the largest dominant swatch (T-232, the colours plugin) of that decode.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measured {
    pub sharpness: Option<f32>,
    pub dhash: Option<u64>,
    pub screenshot: Option<bool>,
    pub swatch: Option<[u8; 3]>,
}

/// What the session knows: a path's stamp when it was measured, none when nobody could read it, and its numbers.
#[derive(Debug, Default)]
pub struct Results {
    map: HashMap<PathBuf, (Option<Stamp>, Measured)>,
}

impl Results {
    /// Record a measurement, of a file that is gone too: it was tried, and the next pass has no need to come for it
    /// (T-639). A sharpness that is not finite counts as none.
    pub fn insert(&mut self, path: PathBuf, stamp: Option<Stamp>, measured: Measured) {
        let measured = Measured {
            sharpness: measured.sharpness.filter(|s| s.is_finite()),
            ..measured
        };
        self.map.insert(path, (stamp, measured));
    }

    /// The files have these names now, from the first to the second.
    pub fn follow(&mut self, moves: &[(&Path, &Path)]) {
        crate::watch::names_follow(&mut self.map, moves);
    }

    /// There is a file called `path` again: when the last one was gone before it was read, this one is new.
    pub fn came(&mut self, path: &Path) {
        if self.map.get(path).is_some_and(|(stamp, _)| stamp.is_none()) {
            self.map.remove(path);
        }
    }

    /// Whether `path` was measured, with a number or without one.
    pub fn has(&self, path: &Path) -> bool {
        self.map.contains_key(path)
    }

    /// The sharpness recorded for `path` (not re-checked against the disk: the pass does that).
    pub fn sharpness(&self, path: &Path) -> Option<f32> {
        self.map.get(path).and_then(|(_, m)| m.sharpness)
    }

    /// The dHash recorded for `path`, from the pass's decode (T-101).
    pub fn dhash(&self, path: &Path) -> Option<u64> {
        self.map.get(path).and_then(|(_, m)| m.dhash)
    }

    /// The screenshot verdict for `path` (T-200): `None` before the pass reached it or for a file
    /// without one.
    pub fn screenshot(&self, path: &Path) -> Option<bool> {
        self.map.get(path).and_then(|(_, m)| m.screenshot)
    }

    /// The largest dominant swatch of `path` (T-232).
    pub fn swatch(&self, path: &Path) -> Option<[u8; 3]> {
        self.map.get(path).and_then(|(_, m)| m.swatch)
    }

    /// The paths and stamps already measured, for the pass to skip what did not change.
    pub fn stamps(&self) -> HashMap<PathBuf, Stamp> {
        self.map
            .iter()
            .filter_map(|(p, (stamp, _))| Some((p.clone(), (*stamp)?)))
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

/// The colour order (T-232, D-280): indices into `swatches` (each picture's largest dominant swatch,
/// given in the list's own order). Colours first by hue, red (0 degrees) through yellow, green and
/// blue to violet and magenta; then greys (a chroma, the largest of R, G, B less the smallest, under
/// `GREY_CHROMA` of 255), dark to light; then the pictures without a swatch. Equal keys keep the
/// list's order.
pub fn colour_order(swatches: &[Option<[u8; 3]>]) -> Vec<usize> {
    let key = |s: &Option<[u8; 3]>| -> (u8, f32) {
        let Some([r, g, b]) = *s else {
            return (2, 0.0);
        };
        let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let chroma = max - min;
        if chroma < GREY_CHROMA {
            return (1, max + min);
        }
        let hue = if max == r {
            60.0 * ((g - b) / chroma).rem_euclid(6.0)
        } else if max == g {
            60.0 * ((b - r) / chroma + 2.0)
        } else {
            60.0 * ((r - g) / chroma + 4.0)
        };
        (0, hue)
    };
    let keys: Vec<(u8, f32)> = swatches.iter().map(key).collect();
    let mut idx: Vec<usize> = (0..swatches.len()).collect();
    idx.sort_by(|&a, &b| {
        keys[a]
            .0
            .cmp(&keys[b].0)
            .then(keys[a].1.total_cmp(&keys[b].1))
    });
    idx
}

/// A swatch whose chroma is under this (of 255) sorts with the greys (T-232).
pub const GREY_CHROMA: f32 = 0.15 * 255.0;

/// What the pass measures besides the sharpness and the dHash: each plugin only when `[plugins]`
/// has it on (D-128).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Extra {
    /// The screenshot plugin (T-200's no-screenshots filter).
    pub screenshot: bool,
    /// The colours plugin (T-232's colour order).
    pub colours: bool,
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
    /// The status line, alt+m's.
    pub fn line(&self) -> String {
        self.line_for("alt+m")
    }

    /// The status line for the key that was refused.
    pub fn line_for(&self, key: &str) -> String {
        match self {
            Refusal::NoPass => format!("{key}: shift+o measures the sharpness first"),
            Refusal::Measuring { done, total } => {
                format!("{key}: measuring {done} / {total}, wait for the pass")
            }
            Refusal::NoNumber => format!("{key}: the shown picture has no sharpness"),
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

/// What alt+d found (T-101, D-271): the pictures to mark, as indices into the list, in its order,
/// and the near-duplicate groups they came from.
#[derive(Debug, PartialEq)]
pub struct Kept {
    pub marks: Vec<usize>,
    pub groups: usize,
}

/// Keep the sharpest (D-271): every picture of a near-duplicate group but its sharpest, as indices
/// into `values` / `hashes` (both in the list's order). A group is pictures whose dHashes are
/// `threshold` bits or fewer apart, joined through each other as `blik dupes` joins them; only
/// pictures with both numbers take part; the sharpest keeps its place, a tie to the first in the
/// list. Refused until the pass is done, so a sharper copy measured later is never marked.
pub fn keep_sharpest(
    state: PassState,
    values: &[Option<f32>],
    hashes: &[Option<u64>],
    threshold: u32,
) -> Result<Kept, Refusal> {
    match state {
        PassState::None => return Err(Refusal::NoPass),
        PassState::Running { done, total } => return Err(Refusal::Measuring { done, total }),
        PassState::Done => {}
    }
    let both: Vec<(usize, f32, u64)> = values
        .iter()
        .zip(hashes)
        .enumerate()
        .filter_map(|(i, (v, h))| Some((i, (*v)?, (*h)?)))
        .collect();
    let only: Vec<u64> = both.iter().map(|&(_, _, h)| h).collect();
    let groups = crate::dupes::near_groups(&only, threshold);
    let mut marks = Vec::new();
    for group in &groups {
        // the group is in list order: a later picture takes the place only when strictly sharper
        let mut keep = group[0];
        for &k in &group[1..] {
            if both[k].1 > both[keep].1 {
                keep = k;
            }
        }
        marks.extend(group.iter().filter(|&&k| k != keep).map(|&k| both[k].0));
    }
    marks.sort_unstable();
    Ok(Kept {
        marks,
        groups: groups.len(),
    })
}

/// One file the pass got through.
#[derive(Debug)]
pub struct Landed {
    pub path: PathBuf,
    /// `None` when the file could not be read at all.
    pub stamp: Option<Stamp>,
    /// The number, or why there is none.
    pub sharpness: Result<f32, String>,
    /// The dHash of the same decode (T-101), when it decoded.
    pub dhash: Option<u64>,
    /// The screenshot verdict (T-200) and the largest swatch (T-232) of the same decode.
    pub screenshot: Option<bool>,
    pub swatch: Option<[u8; 3]>,
    /// Its stamp matched the session's: not measured again, `sharpness` is unused.
    pub skipped: bool,
    /// The read, decode and measure of this file.
    pub ms: f64,
}

#[cfg(feature = "wasm")]
pub use pass::Pass;

#[cfg(feature = "wasm")]
mod pass {
    use super::{Extra, Landed, Stamp, PASS_SIDE};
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
            extra: Extra,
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
                    .spawn(move || work(&paths, &known, &next, &stop, &tx, &*wake, extra))?;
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
        extra: Extra,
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
            let m = match (&rt, stamp, skipped) {
                (_, _, true) => Measure::none("unchanged"),
                (_, None, _) => Measure::none("cannot read the file"),
                (Err(e), _, _) => Measure::none(e),
                (Ok(rt), Some(_), false) => measure(rt, path, extra),
            };
            let landed = Landed {
                path: path.clone(),
                stamp,
                sharpness: m.sharpness,
                dhash: m.dhash,
                screenshot: m.screenshot,
                swatch: m.swatch,
                skipped,
                ms: t.elapsed().as_secs_f64() * 1000.0,
            };
            if tx.send(landed).is_err() {
                return;
            }
            wake();
        }
    }

    /// What one decode gave.
    pub(super) struct Measure {
        sharpness: Result<f32, String>,
        dhash: Option<u64>,
        screenshot: Option<bool>,
        swatch: Option<[u8; 3]>,
    }

    impl Measure {
        fn none(why: &str) -> Measure {
            Measure {
                sharpness: Err(why.to_string()),
                dhash: None,
                screenshot: None,
                swatch: None,
            }
        }
    }

    /// The sharpness of one file and, of the same decode, the dHash (T-101), the screenshot verdict
    /// (T-200: the screenshot plugin and the camera EXIF of the bytes, T-102's rule) and the largest
    /// swatch of the colours plugin (T-232): a JPEG at its scaled decode of at least `PASS_SIDE`,
    /// anything else in full (first frame); videos and books have none. A plugin that fails leaves
    /// its value `None`.
    pub(super) fn measure(rt: &Runtime, path: &Path, extra: Extra) -> Measure {
        // guarded whole: the EXIF reader sees the file's bytes before the decoder does (T-573)
        let read =
            crate::decode::guarded(|| Ok(decode(path))).unwrap_or_else(|e| Err(e.to_string()));
        match read {
            Ok((img, camera)) => Measure {
                sharpness: rt
                    .assess(&img)
                    .map(|o| o.value.sharpness)
                    .map_err(|e| e.to_string()),
                dhash: Some(crate::dupes::dhash(&img)),
                screenshot: extra
                    .screenshot
                    .then(|| rt.screenshot(&img).ok())
                    .flatten()
                    .map(|o| o.value.is_screenshot(camera)),
                swatch: extra
                    .colours
                    .then(|| rt.colours(&img).ok())
                    .flatten()
                    .and_then(|o| o.value.first().map(|s| s.rgb)),
            },
            Err(e) => Measure::none(&e),
        }
    }

    /// The picture at the pass's size, and whether its bytes carry a camera's EXIF (T-102).
    fn decode(path: &Path) -> Result<(crate::DecodedImage, bool), String> {
        if crate::scan::is_video(path) || crate::archive::is_book_name(path) {
            return Err("not a picture".into());
        }
        let bytes = crate::os::read_file(path).map_err(|e| e.to_string())?;
        let camera = exif::Reader::new()
            .read_from_container(&mut std::io::Cursor::new(&bytes))
            .is_ok_and(|e| crate::stats::camera_of(&e));
        let img = match crate::jpeg_thumb::scaled_upright(&bytes, PASS_SIDE) {
            Some(img) => img,
            None => {
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_ascii_lowercase());
                crate::decode::decode_first(ext.as_deref(), &bytes).map_err(|e| e.to_string())?
            }
        };
        Ok((img, camera))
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
    fn colour_order_goes_by_hue_then_greys_dark_to_light_then_none() {
        let v = [
            None,                  // 0: no swatch, last
            Some([20, 20, 200]),   // 1: blue, 240
            Some([200, 200, 200]), // 2: light grey
            Some([220, 30, 20]),   // 3: red, about 3
            Some([30, 30, 30]),    // 4: dark grey
            Some([40, 200, 40]),   // 5: green, 120
            Some([230, 220, 30]),  // 6: yellow, about 57
            Some([150, 40, 200]),  // 7: violet, about 281
            Some([230, 30, 25]),   // 8: red, 1.5 (before 3)
        ];
        assert_eq!(colour_order(&v), vec![8, 3, 6, 5, 1, 7, 4, 2, 0]);
        // equal keys keep the list's order; a faint tint is grey
        assert_eq!(
            colour_order(&[Some([100, 110, 100]), Some([100, 100, 100]), None, None]),
            vec![1, 0, 2, 3]
        );
        assert_eq!(colour_order(&[]), Vec::<usize>::new());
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
    fn keep_sharpest_marks_all_but_the_sharpest_of_each_group() {
        // two groups (0 2 5: hashes 1 bit apart; 1 4: equal) and a single (3), a picture without a
        // number (6) beside group one's hash, a picture without a hash (7)
        let g1 = 0xf0f0_f0f0_f0f0_f0f0u64;
        let g2 = 0x0f0f_0f0f_0f0f_0f0fu64;
        let values = [
            Some(80.0),
            Some(5.0),
            Some(300.0),
            Some(40.0),
            Some(9.0),
            Some(120.0),
            None,
            Some(999.0),
        ];
        let hashes = [
            Some(g1),
            Some(g2),
            Some(g1 ^ 1),
            Some(0x1234_5678_9abc_def0),
            Some(g2),
            Some(g1 ^ 2),
            Some(g1),
            None,
        ];
        let kept = keep_sharpest(PassState::Done, &values, &hashes, 4).unwrap();
        assert_eq!(kept.groups, 2);
        assert_eq!(
            kept.marks,
            vec![0, 1, 5],
            "2 and 4 are their groups' sharpest"
        );
        // a tie goes to the first in the list
        let tie = keep_sharpest(
            PassState::Done,
            &[Some(50.0), Some(50.0)],
            &[Some(g1), Some(g1)],
            4,
        );
        assert_eq!(
            tie,
            Ok(Kept {
                marks: vec![1],
                groups: 1
            })
        );
        // beyond the threshold nothing joins; chained pictures join through the middle one
        let far = keep_sharpest(PassState::Done, &values[..2], &[Some(g1), Some(g2)], 4).unwrap();
        assert_eq!(far.marks, Vec::<usize>::new());
        let chain = [Some(0u64), Some(0b1111), Some(0b1111_1111)];
        let chained = keep_sharpest(
            PassState::Done,
            &[Some(1.0), Some(2.0), Some(3.0)],
            &chain,
            4,
        );
        assert_eq!(chained.unwrap().marks, vec![0, 1]);
        assert_eq!(
            keep_sharpest(PassState::None, &values, &hashes, 4),
            Err(Refusal::NoPass)
        );
        let running = PassState::Running { done: 1, total: 8 };
        let refused = keep_sharpest(running, &values, &hashes, 4).unwrap_err();
        assert_eq!(
            refused.line_for("alt+d"),
            "alt+d: measuring 1 / 8, wait for the pass"
        );
    }

    #[test]
    fn results_drop_numbers_that_are_not_finite() {
        let mut r = Results::default();
        let stamp = Some(Stamp {
            size: 1,
            mtime: None,
        });
        let m = |sharpness| Measured {
            sharpness,
            dhash: Some(9),
            ..Measured::default()
        };
        r.insert("a".into(), stamp, m(Some(f32::NAN)));
        r.insert("b".into(), stamp, m(Some(7.0)));
        assert_eq!(r.sharpness(Path::new("a")), None);
        assert_eq!(r.sharpness(Path::new("b")), Some(7.0));
        assert_eq!(
            r.dhash(Path::new("a")),
            Some(9),
            "the hash stays without a number"
        );
        assert_eq!(r.stamps().len(), 2);
    }

    /// auditer 8056463c (T-639): one pass followed the other for a file of the list that was gone.
    #[test]
    fn a_file_that_is_gone_was_tried() {
        let mut r = Results::default();
        let gone = Path::new("gone");
        r.insert(gone.into(), None, Measured::default());
        assert!(r.has(gone) && r.stamps().is_empty());
        r.came(gone);
        assert!(!r.has(gone), "it is back, and nobody has read it");
        let stamp = Stamp {
            size: 1,
            mtime: None,
        };
        r.insert(gone.into(), Some(stamp), Measured::default());
        r.came(gone);
        assert!(
            r.has(gone),
            "the pass itself asks whether it is another one"
        );
    }

    #[cfg(feature = "wasm")]
    #[test]
    fn the_pass_measures_sharp_above_blurred_and_skips_what_it_knows() {
        use image::{GrayImage, Luma};
        let dir = crate::testutil::temp_root().join("sharpness");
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
            let mut pass = Pass::start(paths.to_vec(), known, 3, Extra::default(), || {}).unwrap();
            let mut got = Vec::new();
            let t = std::time::Instant::now();
            while !pass.finished() && t.elapsed() < crate::testutil::PATIENCE {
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
        // with libjpeg-turbo the JPEG went through the 1/2 scale (1200 px wide, 600 covers 512) and
        // still reads alike; without it (`turbo` off) there is no scaled decode and it was decoded in full
        assert_eq!(
            crate::jpeg_thumb::scaled_upright(&std::fs::read(&paths[2]).unwrap(), 512).is_some(),
            cfg!(feature = "turbo")
        );
        let mut known = Results::default();
        for l in &got {
            let m = Measured {
                sharpness: l.sharpness.clone().ok(),
                dhash: l.dhash,
                screenshot: l.screenshot,
                swatch: l.swatch,
            };
            known.insert(l.path.clone(), l.stamp, m);
        }
        let again = run(known.stamps());
        assert!(again.iter().all(|l| l.skipped), "{again:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(feature = "wasm")]
    #[test]
    fn the_pass_keeps_the_screenshot_verdict_and_the_largest_swatch_when_asked() {
        use image::{Rgb, RgbImage};
        let dir = crate::testutil::temp_root().join("extra");
        std::fs::create_dir_all(&dir).unwrap();
        // a screen: white with thin black rules (flat fills crossed by sharp edges); a red photo-like
        // picture: a smooth red with a soft ripple
        let screen = RgbImage::from_fn(800, 600, |x, y| {
            if x % 40 < 2 || y % 24 < 2 {
                Rgb([0, 0, 0])
            } else {
                Rgb([250, 250, 250])
            }
        });
        let red = RgbImage::from_fn(800, 600, |x, y| {
            let w = ((x as f32 / 37.0).sin() * (y as f32 / 23.0).cos() * 25.0) as i32;
            Rgb([
                (200 + w).clamp(0, 255) as u8,
                (30 + w / 2).clamp(0, 255) as u8,
                25,
            ])
        });
        let paths = [dir.join("screen.png"), dir.join("red.png")];
        screen.save(&paths[0]).unwrap();
        red.save(&paths[1]).unwrap();
        let run = |extra| {
            let mut pass = Pass::start(paths.to_vec(), HashMap::new(), 2, extra, || {}).unwrap();
            let t = std::time::Instant::now();
            let mut got = Vec::new();
            while !pass.finished() && t.elapsed() < crate::testutil::PATIENCE {
                got.extend(pass.take());
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            got.extend(pass.take());
            got.sort_by_key(|l: &Landed| paths.iter().position(|p| *p == l.path));
            got
        };
        let both = Extra {
            screenshot: true,
            colours: true,
        };
        let got = run(both);
        assert_eq!(got[0].screenshot, Some(true), "{:?}", got[0]);
        assert_eq!(got[1].screenshot, Some(false), "{:?}", got[1]);
        let [r, g, b] = got[1].swatch.unwrap();
        assert!(r > 150 && g < 80 && b < 80, "{:?}", got[1].swatch);
        // off: none asked
        let off = run(Extra::default());
        assert!(off
            .iter()
            .all(|l| l.screenshot.is_none() && l.swatch.is_none()));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[cfg(feature = "wasm")]
    #[test]
    fn the_pass_hashes_copies_near_and_alt_d_keeps_the_sharpest() {
        use image::{GrayImage, Luma};
        let dir = crate::testutil::temp_root().join("keepsharp");
        std::fs::create_dir_all(&dir).unwrap();
        // broad waves (what the 9 x 8 hash sees) with fine squares on top (what the sharpness sees)
        let scene = |phase: f32, fx: f32, fy: f32| {
            GrayImage::from_fn(1200, 900, move |x, y| {
                let wave = 110.0 + 80.0 * (x as f32 / fx + y as f32 / fy + phase).sin();
                let fine = if (x / 8 + y / 8) % 2 == 0 {
                    25.0
                } else {
                    -25.0
                };
                Luma([(wave + fine).clamp(0.0, 255.0) as u8])
            })
        };
        let a = scene(0.0, 150.0, 97.0);
        let other = scene(1.0, 60.0, -45.0);
        let paths = [
            dir.join("a.png"),
            dir.join("a-soft.png"),
            dir.join("a.jpg"),
            dir.join("other.png"),
        ];
        a.save(&paths[0]).unwrap();
        image::imageops::blur(&a, 3.0).save(&paths[1]).unwrap();
        a.save(&paths[2]).unwrap();
        other.save(&paths[3]).unwrap();
        let mut pass =
            Pass::start(paths.to_vec(), HashMap::new(), 2, Extra::default(), || {}).unwrap();
        let mut got = Vec::new();
        let t = std::time::Instant::now();
        while !pass.finished() && t.elapsed() < crate::testutil::PATIENCE {
            got.extend(pass.take());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        got.extend(pass.take());
        got.sort_by_key(|l: &Landed| paths.iter().position(|p| *p == l.path));
        let hashes: Vec<Option<u64>> = got.iter().map(|l| l.dhash).collect();
        let values: Vec<Option<f32>> = got.iter().map(|l| l.sharpness.clone().ok()).collect();
        let h: Vec<u64> = hashes.iter().map(|h| h.unwrap()).collect();
        assert_eq!(
            crate::dupes::near_groups(&h, crate::dupes::DEFAULT_THRESHOLD),
            vec![vec![0, 1, 2]],
            "hashes {h:x?}"
        );
        let kept = keep_sharpest(
            PassState::Done,
            &values,
            &hashes,
            crate::dupes::DEFAULT_THRESHOLD,
        )
        .unwrap();
        assert_eq!(kept.groups, 1);
        // the blurred copy is marked and one of the two sharp copies kept; the other scene never
        assert!(kept.marks.contains(&1), "{kept:?} {values:?}");
        assert_eq!(kept.marks.len(), 2, "{kept:?} {values:?}");
        assert!(!kept.marks.contains(&3));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
