//! Capture times for shift+o's time order (T-327, D-341 R4): EXIF DateTimeOriginal, else
//! DateTimeDigitized, else the file's modification time, read on worker threads so a folder on a
//! slow mount never holds the window thread.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

use crate::organize::{self, CaptureDate};

/// Where a capture time came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// DateTimeOriginal or DateTimeDigitized.
    Exif,
    /// The file's modification time: a copy or a download resets it.
    FileTime,
}

/// One file's capture time and where it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Captured {
    pub date: CaptureDate,
    pub source: Source,
}

/// The capture time of `path`: EXIF first, then the file's time; `None` when neither can be read
/// (the file is gone or unreadable).
pub fn read(path: &Path) -> Option<Captured> {
    if let Some(date) = organize::capture_date(path) {
        return Some(Captured {
            date,
            source: Source::Exif,
        });
    }
    organize::mtime_date(path).map(|date| Captured {
        date,
        source: Source::FileTime,
    })
}

/// The indices of `times` oldest first; equal times keep their order (a burst within one second
/// stays in the list's order, usually the camera's numbering), and pictures without a time go last
/// in their own order.
pub fn time_order(times: &[Option<CaptureDate>]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..times.len()).collect();
    // a stable sort: ties keep the list's order
    idx.sort_by(|&a, &b| match (times[a], times[b]) {
        (Some(x), Some(y)) => x.cmp(&y),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    idx
}

/// Seconds since 1970-01-01 of a capture time, for gaps between two pictures only: no time zone, both
/// ends are the same camera clock (the days-from-civil count, proleptic Gregorian).
pub fn seconds(d: &CaptureDate) -> i64 {
    let (y, m) = if d.month <= 2 {
        (i64::from(d.year) - 1, i64::from(d.month) + 9)
    } else {
        (i64::from(d.year), i64::from(d.month) - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + i64::from(d.day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + i64::from(d.hour) * 3600 + i64::from(d.minute) * 60 + i64::from(d.second)
}

/// The first index of each time group of a list in time order (T-328, D-341 R5): a gap of more than
/// `gap_s` seconds between two neighbours starts a group, so equal times never split one; the pictures
/// without a time (last in the time order) are one group of their own. Empty for an empty list, else
/// it starts with 0.
pub fn group_starts(times: &[Option<CaptureDate>], gap_s: u32) -> Vec<usize> {
    let mut starts = Vec::new();
    for (i, t) in times.iter().enumerate() {
        let new = match (i.checked_sub(1).map(|p| times[p]), t) {
            (None, _) => true,
            (Some(Some(a)), Some(b)) => (seconds(b) - seconds(&a)).abs() > i64::from(gap_s),
            (Some(None), None) => false,
            // a time beside one without: the timeless ones are their own group
            _ => true,
        };
        if new {
            starts.push(i);
        }
    }
    starts
}

/// The group of index `at` among `starts` (from [`group_starts`]) in a list of `len`: its number from
/// 0, its first index and its size. `None` when `at` is past the list or there are no groups.
pub fn group_of(starts: &[usize], len: usize, at: usize) -> Option<(usize, usize, usize)> {
    if at >= len || starts.first() != Some(&0) {
        return None;
    }
    let g = starts.partition_point(|&s| s <= at) - 1;
    let end = starts.get(g + 1).copied().unwrap_or(len);
    Some((g, starts[g], end - starts[g]))
}

/// One file the pass read.
#[derive(Debug)]
pub struct Read {
    pub path: PathBuf,
    pub captured: Option<Captured>,
}

/// The time pass: `workers` threads read the files of `paths` in order and send each as it is read.
/// Dropping it (a new list) stops the workers after the file each is on.
pub struct Pass {
    rx: Receiver<Read>,
    cancel: Arc<AtomicBool>,
    total: usize,
    done: usize,
}

impl Pass {
    /// Start reading `paths` on `workers` threads (at least one). `wake` runs after each file.
    pub fn start(
        paths: Vec<PathBuf>,
        workers: usize,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> std::io::Result<Pass> {
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let total = paths.len();
        let paths = Arc::new(paths);
        let next = Arc::new(AtomicUsize::new(0));
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(wake);
        for _ in 0..workers.clamp(1, total.max(1)) {
            let (stop, paths, next, wake, tx) = (
                cancel.clone(),
                paths.clone(),
                next.clone(),
                wake.clone(),
                tx.clone(),
            );
            std::thread::Builder::new()
                .name("blik-captime".into())
                .spawn(move || work(&paths, &next, &stop, &tx, &*wake))?;
        }
        Ok(Pass {
            rx,
            cancel,
            total,
            done: 0,
        })
    }

    /// The files read since the last call.
    pub fn take(&mut self) -> Vec<Read> {
        let got: Vec<Read> = self.rx.try_iter().collect();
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

fn work(
    paths: &[PathBuf],
    next: &AtomicUsize,
    stop: &AtomicBool,
    tx: &Sender<Read>,
    wake: &dyn Fn(),
) {
    while !stop.load(Ordering::Relaxed) {
        let i = next.fetch_add(1, Ordering::Relaxed);
        let Some(path) = paths.get(i) else {
            return;
        };
        let captured = read(path);
        if tx
            .send(Read {
                path: path.clone(),
                captured,
            })
            .is_err()
        {
            return;
        }
        wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::encode::{self, Format, Meta, Settings};
    use std::time::{Duration, Instant};

    fn date(y: u16, mo: u8, d: u8, h: u8, mi: u8, s: u8) -> CaptureDate {
        CaptureDate {
            year: y,
            month: mo,
            day: d,
            hour: h,
            minute: mi,
            second: s,
        }
    }

    #[test]
    fn seconds_count_across_days_months_and_leap_years() {
        assert_eq!(seconds(&date(1970, 1, 1, 0, 0, 0)), 0);
        // `date -u -d 2026-11-24T10:20:30 +%s`
        assert_eq!(seconds(&date(2026, 11, 24, 10, 20, 30)), 1_795_515_630);
        let gap = |a, b| seconds(&b) - seconds(&a);
        assert_eq!(
            gap(date(2024, 2, 28, 23, 59, 59), date(2024, 2, 29, 0, 0, 0)),
            1
        );
        assert_eq!(
            gap(date(2024, 2, 29, 23, 59, 59), date(2024, 3, 1, 0, 0, 0)),
            1
        );
        assert_eq!(
            gap(date(2023, 2, 28, 23, 59, 59), date(2023, 3, 1, 0, 0, 0)),
            1
        );
        assert_eq!(
            gap(date(2016, 12, 31, 23, 59, 58), date(2017, 1, 1, 0, 0, 1)),
            3
        );
        assert_eq!(
            gap(date(2000, 2, 28, 12, 0, 0), date(2000, 3, 1, 12, 0, 0)),
            2 * 86_400
        );
        assert_eq!(
            gap(date(1900, 2, 28, 12, 0, 0), date(1900, 3, 1, 12, 0, 0)),
            86_400
        );
    }

    #[test]
    fn groups_split_on_gaps_over_the_threshold() {
        let t = |s: u8| Some(date(2026, 5, 1, 12, 0, s));
        // 0 1 1 4 | 9 9 12 | 20, gap 3: 1 -> 4 is 3 (no split), 4 -> 9 is 5, 12 -> 20 is 8
        let times = [t(0), t(1), t(1), t(4), t(9), t(9), t(12), t(20)];
        assert_eq!(group_starts(&times, 3), vec![0, 4, 7]);
        // equal times never split, even at gap 0
        assert_eq!(group_starts(&[t(5), t(5), t(5)], 0), vec![0]);
        assert_eq!(group_starts(&[t(5), t(6)], 0), vec![0, 1]);
        // a gap across midnight counts in seconds
        let late = Some(date(2026, 5, 1, 23, 59, 59));
        let early = Some(date(2026, 5, 2, 0, 0, 2));
        assert_eq!(group_starts(&[late, early], 3), vec![0]);
        assert_eq!(group_starts(&[late, early], 2), vec![0, 1]);
        assert!(group_starts(&[], 3).is_empty());
    }

    #[test]
    fn pictures_without_a_time_are_one_group_of_their_own() {
        let t = |s: u8| Some(date(2026, 5, 1, 12, 0, s));
        assert_eq!(group_starts(&[t(0), t(1), None, None], 3), vec![0, 2]);
        assert_eq!(group_starts(&[None, None, None], 3), vec![0]);
        // not in time order (a time after the timeless ones): it still splits, never panics
        assert_eq!(group_starts(&[None, t(0), t(1)], 3), vec![0, 1]);
    }

    #[test]
    fn group_of_names_the_number_start_and_size() {
        let starts = [0, 4, 7];
        assert_eq!(group_of(&starts, 8, 0), Some((0, 0, 4)));
        assert_eq!(group_of(&starts, 8, 3), Some((0, 0, 4)));
        assert_eq!(group_of(&starts, 8, 4), Some((1, 4, 3)));
        assert_eq!(group_of(&starts, 8, 7), Some((2, 7, 1)));
        assert_eq!(group_of(&starts, 8, 8), None);
        assert_eq!(group_of(&[], 0, 0), None);
    }

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("blik-capture-{}-{name}", std::process::id()));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// TIFF: IFD0 -> Exif IFD holding one ASCII date `tag` (0x9003 original / 0x9004 digitized).
    fn exif_date(tag: u16, date: &str) -> Vec<u8> {
        let mut t = b"II\x2a\x00\x08\x00\x00\x00".to_vec();
        t.extend_from_slice(&1u16.to_le_bytes());
        t.extend_from_slice(&0x8769u16.to_le_bytes());
        t.extend_from_slice(&4u16.to_le_bytes());
        t.extend_from_slice(&1u32.to_le_bytes());
        t.extend_from_slice(&26u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        t.extend_from_slice(&1u16.to_le_bytes());
        t.extend_from_slice(&tag.to_le_bytes());
        t.extend_from_slice(&2u16.to_le_bytes());
        t.extend_from_slice(&20u32.to_le_bytes());
        t.extend_from_slice(&44u32.to_le_bytes());
        t.extend_from_slice(&0u32.to_le_bytes());
        t.extend_from_slice(date.as_bytes());
        t.push(0);
        t
    }

    fn photo(dir: &Path, name: &str, exif: Option<Vec<u8>>) -> PathBuf {
        let img = crate::DecodedImage {
            width: 8,
            height: 8,
            rgba: vec![120; 8 * 8 * 4],
        };
        let meta = exif.map(|e| Meta {
            exif: Some(e),
            ..Meta::default()
        });
        let s = Settings {
            quality: 80,
            avif_speed: 10,
            webp_lossless: false,
        };
        let bytes = encode::encode(&img, Format::Jpeg, s, meta.as_ref())
            .unwrap()
            .bytes;
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn the_order_is_oldest_first_ties_keep_the_list_order_and_no_time_goes_last() {
        let t = [
            Some(date(2026, 5, 2, 10, 0, 0)),
            None,
            Some(date(2025, 12, 31, 23, 59, 59)),
            Some(date(2026, 5, 2, 10, 0, 0)),
            None,
            Some(date(2026, 5, 2, 9, 59, 59)),
        ];
        assert_eq!(time_order(&t), vec![2, 5, 0, 3, 1, 4]);
        assert_eq!(time_order(&[]), Vec::<usize>::new());
        assert_eq!(time_order(&[None, None]), vec![0, 1]);
    }

    #[test]
    fn exif_original_then_digitized_then_the_file_time() {
        let d = scratch("sources");
        let orig = photo(&d, "a.jpg", Some(exif_date(0x9003, "2024:03:09 08:07:06")));
        let digi = photo(&d, "b.jpg", Some(exif_date(0x9004, "2023:01:02 03:04:05")));
        let none = photo(&d, "c.jpg", None);
        let blank = photo(&d, "d.jpg", Some(exif_date(0x9003, "    :  :     :  :  ")));
        let when = filetime::FileTime::from_unix_time(1_700_000_000, 0);
        filetime::set_file_mtime(&none, when).unwrap();
        filetime::set_file_mtime(&blank, when).unwrap();
        assert_eq!(
            read(&orig),
            Some(Captured {
                date: date(2024, 3, 9, 8, 7, 6),
                source: Source::Exif
            })
        );
        assert_eq!(
            read(&digi).map(|c| (c.date, c.source)),
            Some((date(2023, 1, 2, 3, 4, 5), Source::Exif))
        );
        let file_time = organize::local_time(1_700_000_000).unwrap();
        assert_eq!(
            read(&none),
            Some(Captured {
                date: file_time,
                source: Source::FileTime
            })
        );
        // a blank date counts as none: the file's time
        assert_eq!(read(&blank).map(|c| c.source), Some(Source::FileTime));
        assert_eq!(read(&d.join("gone.jpg")), None);
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn the_pass_reads_every_file_once_on_several_workers() {
        let d = scratch("pass");
        let mut paths = Vec::new();
        for i in 0..12u8 {
            let p = photo(
                &d,
                &format!("{i:02}.jpg"),
                Some(exif_date(
                    0x9003,
                    &format!("2026:01:01 00:00:{:02}", 59 - i),
                )),
            );
            paths.push(p);
        }
        paths.push(d.join("missing.jpg"));
        // each read wakes this thread, as it repaints the window in the app
        let (woke, wakes) = channel();
        let mut pass = Pass::start(paths.clone(), 3, move || {
            let _ = woke.send(());
        })
        .unwrap();
        assert_eq!(pass.total(), 13);
        let mut got = Vec::new();
        let t = Instant::now();
        while !pass.finished() && t.elapsed() < Duration::from_secs(10) {
            if wakes.recv_timeout(Duration::from_secs(10)).is_err() {
                break;
            }
            got.extend(pass.take());
        }
        assert!(pass.finished(), "{} of 13", pass.done());
        let mut seen: Vec<PathBuf> = got.iter().map(|r| r.path.clone()).collect();
        seen.sort();
        let mut want = paths.clone();
        want.sort();
        assert_eq!(seen, want);
        let missing = got
            .iter()
            .find(|r| r.path.ends_with("missing.jpg"))
            .unwrap();
        assert_eq!(missing.captured, None);
        let first = got.iter().find(|r| r.path.ends_with("00.jpg")).unwrap();
        assert_eq!(
            first.captured.map(|c| c.date),
            Some(date(2026, 1, 1, 0, 0, 59))
        );
        crate::testutil::remove_tree(&d);
    }
}
