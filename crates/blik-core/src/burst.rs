//! Bursts (D-424, DESIGN 46.5): runs of pictures taken one right after the other, found in the list's own
//! order from the times that are known so far. No file is read here: what a run still needs to be sure of
//! its ends is named, and the caller reads it.

use std::ffi::OsStr;
use std::ops::Range;

/// Pictures a burst has at least; a RAW and the JPEG beside it are one.
pub const LEAST: usize = 3;
/// More files than this with one file time after the other are a copy, not a burst; and so is a list of nothing
/// else, an unpacked folder: one line over all of it would tell nothing.
pub const COPY: usize = 50;
/// Files written faster than one in this many nanoseconds are a copy too: no camera writes so fast.
const WRITTEN_NS: i128 = 100_000_000;
/// Pictures read at once beyond the ends of what is asked for.
const AHEAD: usize = 8;

/// `[grid] bursts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Show {
    /// A line joins a burst's pictures.
    #[default]
    Line,
    /// One cell for each burst, from the start.
    Folded,
    Off,
}

/// What is known about one picture's time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    Unread,
    /// No picture (a video, a book), or a file without a time: it ends a burst.
    None,
    Taken {
        /// Seconds, for the distance to a neighbour only.
        secs: i64,
        /// The file time's part of a second, 0 where none is kept.
        nanos: u32,
        /// From the file's modification time: a guess.
        by_file: bool,
    },
}

/// One burst: its pictures in the list, and whether the file times say so.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub range: Range<usize>,
    pub by_file: bool,
}

/// The bursts that touch a part of the list, and the pictures to read before the others are known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub runs: Vec<Run>,
    pub unread: Vec<usize>,
}

/// The bursts with a picture in `part` of a list of `n`. `at` tells a picture's time, `stem` its name
/// without the ending. A burst whose end is not read yet is not among them.
pub fn find<'a>(
    part: Range<usize>,
    n: usize,
    gap_s: u32,
    at: impl Fn(usize) -> At,
    stem: impl Fn(usize) -> Option<&'a OsStr>,
) -> Found {
    let part = part.start.min(n)..part.end.min(n);
    if part.is_empty() {
        return Found::default();
    }
    let joins = |a: usize, b: usize| match (at(a), at(b)) {
        (
            At::Taken { secs, by_file, .. },
            At::Taken {
                secs: other,
                by_file: too,
                ..
            },
        ) => by_file == too && secs.abs_diff(other) <= u64::from(gap_s),
        _ => false,
    };
    let guess = |i: usize| matches!(at(i), At::Taken { by_file: true, .. });
    // the runs at both ends go on outside; a copied folder is one long run, its end is of no interest
    let (mut a, mut b) = (part.start, part.end);
    while a > 0 && joins(a - 1, a) && !(guess(a) && part.start - a > COPY) {
        a -= 1;
    }
    while b < n && joins(b - 1, b) && !(guess(b - 1) && b - part.end > COPY) {
        b += 1;
    }
    let is_unread = |i: &usize| at(*i) == At::Unread;
    // the longer a run already is, the more of it is read at once
    let ahead = AHEAD.max(b - a - part.len());
    let taken = |i: usize| matches!(at(i), At::Taken { .. });
    let mut unread: Vec<usize> = Vec::new();
    if a > 0 && (taken(a) || at(a) == At::Unread) && at(a - 1) == At::Unread {
        unread.extend((a.saturating_sub(ahead)..a).filter(is_unread));
    }
    unread.extend(part.clone().filter(is_unread));
    if b < n && (taken(b - 1) || at(b - 1) == At::Unread) && at(b) == At::Unread {
        unread.extend((b..(b + ahead).min(n)).filter(is_unread));
    }

    let mut runs = Vec::new();
    let mut first = a;
    while first < b {
        let mut end = first + 1;
        let mut shots = 1;
        while end < b && joins(end - 1, end) {
            shots += usize::from(stem(end - 1) != stem(end));
            end += 1;
        }
        let sure = !(first > 0 && at(first - 1) == At::Unread || end < n && at(end) == At::Unread);
        let by_file = guess(first);
        let copied = by_file
            && (end - first > COPY || end - first == n || written_at_once((first..end).map(&at)));
        if sure && shots >= LEAST && !copied {
            let range = first..end;
            runs.push(Run { range, by_file });
        }
        first = end;
    }
    Found { runs, unread }
}

/// Whether these file times are a copy's or a download's: less than 0.1 s from one to the next on average. Whole
/// seconds alone tell nothing, a card's file system keeps no more.
fn written_at_once(times: impl Iterator<Item = At>) -> bool {
    let (mut n, mut min, mut max, mut parts) = (0, i128::MAX, i128::MIN, false);
    for t in times {
        let At::Taken { secs, nanos, .. } = t else {
            continue;
        };
        let ns = i128::from(secs) * 1_000_000_000 + i128::from(nanos);
        (min, max) = (min.min(ns), max.max(ns));
        parts |= nanos != 0;
        n += 1;
    }
    parts && n > 1 && max - min < WRITTEN_NS * (n - 1)
}

/// Where each cell's pictures start when every run of `folds` (in order, none over another) shares one cell,
/// and the list's end behind them. Empty without a run: every picture has its own cell.
pub fn cell_starts(n: usize, folds: impl IntoIterator<Item = Range<usize>>) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut next = 0;
    let mut any = false;
    for f in folds {
        out.extend(next..f.start);
        out.push(f.start);
        next = f.end;
        any = true;
    }
    if !any {
        return Vec::new();
    }
    out.extend(next..=n);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exif(secs: i64) -> At {
        At::Taken {
            secs,
            nanos: 0,
            by_file: false,
        }
    }

    fn file(secs: i64) -> At {
        At::Taken {
            secs,
            nanos: 0,
            by_file: true,
        }
    }

    /// The whole list, every picture with a name of its own.
    fn all(list: &[At], gap: u32) -> Found {
        part(list, 0..list.len(), gap)
    }

    fn part(list: &[At], on: Range<usize>, gap: u32) -> Found {
        let names: Vec<std::ffi::OsString> =
            (0..list.len()).map(|i| format!("P{i}").into()).collect();
        find(on, list.len(), gap, |i| list[i], |i| Some(&names[i]))
    }

    /// Each burst's first picture and the one after its last.
    fn ranges(f: &Found) -> Vec<(usize, usize)> {
        let ends = |r: &Run| (r.range.start, r.range.end);
        f.runs.iter().map(ends).collect()
    }

    #[test]
    fn three_a_second_apart_are_a_burst_and_two_are_none() {
        let list = [0, 10, 11, 12, 30, 31, 50, 50, 50, 50].map(exif);
        let f = all(&list, 1);
        assert_eq!(ranges(&f), [(1, 4), (6, 10)]);
        assert!(f.unread.is_empty() && f.runs.iter().all(|r| !r.by_file));
        // each to the one before, not to the first: a long one stays one
        let long: Vec<At> = (0..200).map(exif).collect();
        assert_eq!(ranges(&all(&long, 1)), [(0, 200)]);
        // the setting widens it, 0 asks for the same second
        assert_eq!(ranges(&all(&[0, 3, 6].map(exif), 3)), [(0, 3)]);
        assert_eq!(ranges(&all(&[0, 3, 6].map(exif), 2)), []);
        assert_eq!(ranges(&all(&[5, 5, 5, 6].map(exif), 0)), [(0, 3)]);
        // a list from the newest to the oldest
        assert_eq!(ranges(&all(&[12, 11, 10, 0].map(exif), 1)), [(0, 3)]);
    }

    #[test]
    fn file_times_make_a_guess_and_a_copied_folder_none() {
        let f = all(&[7, 8, 9, 60].map(file), 1);
        assert_eq!(ranges(&f), [(0, 3)]);
        assert!(f.runs[0].by_file);
        // beside an older picture
        let copied = |n: usize| [vec![file(1)], vec![file(100); n]].concat();
        assert_eq!(ranges(&all(&copied(50), 1)), [(1, 51)]);
        assert_eq!(ranges(&all(&copied(51), 1)), []);
        // an unpacked folder: nothing else is in the list
        assert_eq!(ranges(&all(&[file(100); 9], 1)), []);
        assert_eq!(ranges(&all(&[exif(100); 9], 1)), [(0, 9)]);
        // written 30 ms apart, in any order, across a full second: no camera does; 200 ms apart one does
        let every = |ms: i64| {
            let one = |i: i64| At::Taken {
                secs: 100 + (i * 7 % 12) * ms / 1000,
                nanos: ((i * 7 % 12) * ms % 1000 * 1_000_000 + 1) as u32,
                by_file: true,
            };
            [vec![file(1)], (0..12).map(one).collect()].concat()
        };
        assert_eq!(ranges(&all(&every(30), 1)), []);
        assert_eq!(ranges(&all(&every(200), 3)), [(1, 13)]);
        // with EXIF the number does not matter
        assert_eq!(ranges(&all(&vec![exif(100); 51], 1)), [(0, 51)]);
        // the camera's clock and the disk's are never compared
        assert_eq!(ranges(&all(&[exif(1), exif(1), file(1), file(1)], 1)), []);
    }

    #[test]
    fn a_video_ends_a_burst_and_a_raw_with_its_jpeg_is_one_picture() {
        let list = [exif(1), exif(1), At::None, exif(1), exif(1), exif(2)];
        assert_eq!(ranges(&all(&list, 1)), [(3, 6)]);
        let names = ["a", "a", "b", "b", "c", "c"].map(std::ffi::OsString::from);
        let of = |n: usize| find(0..n, n, 1, |_| exif(1), |i| Some(names[i].as_os_str()));
        assert_eq!(ranges(&of(4)), []);
        assert_eq!(ranges(&of(6)), [(0, 6)]);
    }

    #[test]
    fn only_the_part_asked_for_is_read_and_its_ends_as_far_as_they_go() {
        // 300 pictures, a burst from 90 to 119, the screen shows 100 to 109
        let real: Vec<At> = (0..300)
            .map(|i| {
                exif(match i {
                    90..120 => 5000 + i / 4,
                    _ => i * 60,
                })
            })
            .collect();
        let mut known = vec![At::Unread; 300];
        let mut rounds = 0;
        loop {
            let f = part(&known, 100..110, 1);
            if f.unread.is_empty() {
                assert_eq!(ranges(&f), [(90, 120)]);
                break;
            }
            // not told before both its ends are sure
            assert_eq!(ranges(&f), []);
            for i in f.unread {
                known[i] = real[i];
            }
            rounds += 1;
        }
        let read = known.iter().filter(|a| **a != At::Unread).count();
        assert!((32..=60).contains(&read) && rounds <= 4, "{read} {rounds}");
        // a copied folder is not read to its end for that
        let mut known = vec![At::Unread; 3000];
        loop {
            let f = part(&known, 1000..1040, 1);
            if f.unread.is_empty() {
                assert_eq!(ranges(&f), []);
                break;
            }
            for i in f.unread {
                known[i] = file(9);
            }
        }
        let read = known.iter().filter(|a| **a != At::Unread).count();
        assert!(read <= 40 + 4 * COPY, "{read}");
    }

    #[test]
    fn a_screen_without_bursts_asks_for_a_few_beside_it_and_no_more() {
        let mut known = vec![At::Unread; 100];
        for round in 0..3 {
            let f = part(&known, 40..60, 1);
            if f.unread.is_empty() {
                assert!(round <= 2);
                return;
            }
            for i in f.unread {
                known[i] = exif(i as i64 * 100);
            }
        }
        panic!("never done");
    }

    #[test]
    fn folds_share_one_cell() {
        assert_eq!(cell_starts(5, []), [] as [usize; 0]);
        assert_eq!(cell_starts(7, Some(1..4)), [0, 1, 4, 5, 6, 7]);
        assert_eq!(cell_starts(6, [0..3, 3..6]), [0, 3, 6]);
    }
}
