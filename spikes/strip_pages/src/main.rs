//! Spike S30 (T-113): where does each page of a tall comic strip start and end?
//!
//! Three finders on the strip's luma, rows only (the strip is never cut sideways):
//! - G, gutters: runs of at least `GUTTER_MIN` rows whose luma spans at most `FLAT_SPAN` levels
//!   across the full width (a white or black band between pages). A page boundary is the run.
//! - S, seams: for strips with no gutter, a row whose mean absolute difference from the row above
//!   is a strong outlier against its neighbourhood (two unrelated pages meet there).
//! - P, period: the page height, the median gap between successive boundaries, and whether the
//!   strip's height is a whole multiple of it (plus the gutters).
//!
//! Scored against the known layout of bench/images/public-strips (make-sets.py `public_strips`:
//! frames 1600 x 1200, 40 px white gutters for a and b, none for c, d one photo).
//!
//!   strip-pages FILE...
//!
//! Prints one line per file: the boundaries found, right / false / missed, ms to decode and to
//! find. Spike code: never promoted.

use std::path::Path;
use std::time::Instant;

/// A row is flat when its luma spans at most this many levels (JPEG Q90 noise in a white band).
const FLAT_SPAN: u8 = 12;
/// The shortest gutter, in rows.
const GUTTER_MIN: usize = 6;
/// A seam row's difference is at least this many times the median of its neighbourhood...
const SEAM_RATIO: f32 = 6.0;
/// ...and at least this many levels on average.
const SEAM_MIN: f32 = 12.0;
/// The neighbourhood a seam is judged against, rows above and below.
const SEAM_WINDOW: usize = 64;
/// Two seams closer than this are one.
const SEAM_GAP: usize = 32;

struct Rows {
    /// Per row: luma span (max - min) across the width.
    span: Vec<u8>,
    /// Per row: mean absolute luma difference from the row above (0 for the first).
    diff: Vec<f32>,
}

fn rows(luma: &[u8], w: usize, h: usize) -> Rows {
    let mut span = Vec::with_capacity(h);
    let mut diff = Vec::with_capacity(h);
    for y in 0..h {
        let r = &luma[y * w..(y + 1) * w];
        let (lo, hi) = r.iter().fold((255u8, 0u8), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        span.push(hi - lo);
        if y == 0 {
            diff.push(0.0);
        } else {
            let up = &luma[(y - 1) * w..y * w];
            let s: u64 = r.iter().zip(up).map(|(a, b)| a.abs_diff(*b) as u64).sum();
            diff.push(s as f32 / w as f32);
        }
    }
    Rows { span, diff }
}

/// G: the flat runs not touching the strip's top or bottom, as (first row, end row).
fn gutters(r: &Rows) -> Vec<(usize, usize)> {
    let h = r.span.len();
    let mut out = Vec::new();
    let mut y = 0;
    while y < h {
        if r.span[y] <= FLAT_SPAN {
            let start = y;
            while y < h && r.span[y] <= FLAT_SPAN {
                y += 1;
            }
            if y - start >= GUTTER_MIN && start > 0 && y < h {
                out.push((start, y));
            }
        } else {
            y += 1;
        }
    }
    out
}

/// S: the rows where two unrelated pages meet (the row's difference is an outlier).
fn seams(r: &Rows) -> Vec<usize> {
    let h = r.diff.len();
    let mut cands: Vec<(usize, f32)> = Vec::new();
    for y in 1..h {
        let lo = y.saturating_sub(SEAM_WINDOW);
        let hi = (y + SEAM_WINDOW).min(h);
        let mut win: Vec<f32> = r.diff[lo..hi].to_vec();
        win.sort_by(f32::total_cmp);
        let med = win[win.len() / 2].max(0.5);
        let d = r.diff[y];
        if d >= SEAM_MIN && d >= SEAM_RATIO * med {
            cands.push((y, d));
        }
    }
    // the strongest of each cluster
    let mut out: Vec<(usize, f32)> = Vec::new();
    for (y, d) in cands {
        match out.last_mut() {
            Some((ly, ld)) if y - *ly < SEAM_GAP => {
                if d > *ld {
                    *ly = y;
                    *ld = d;
                }
            }
            _ => out.push((y, d)),
        }
    }
    out.into_iter().map(|(y, _)| y).collect()
}

/// P: the page height from the boundaries' gaps, and whether the strip is a whole multiple.
fn period(bounds: &[(usize, usize)], h: usize) -> Option<(usize, bool)> {
    if bounds.is_empty() {
        return None;
    }
    // page heights: from the top to the first boundary, between boundaries, to the bottom
    let mut pages = Vec::new();
    let mut top = 0;
    for &(s, e) in bounds {
        pages.push(s - top);
        top = e;
    }
    pages.push(h - top);
    let mut sorted = pages.clone();
    sorted.sort_unstable();
    let p = sorted[sorted.len() / 2];
    let even = pages.iter().all(|&q| q.abs_diff(p) * 50 <= p);
    Some((p, even))
}

/// How strongly row `y` (and the rows beside it) stands out from its neighbourhood: its difference
/// over the median difference of the `SEAM_WINDOW` rows around it.
fn seam_ratio(r: &Rows, y: usize) -> f32 {
    let h = r.diff.len();
    let lo = y.saturating_sub(SEAM_WINDOW);
    let hi = (y + SEAM_WINDOW).min(h);
    let mut win: Vec<f32> = r.diff[lo..hi].to_vec();
    win.sort_by(f32::total_cmp);
    let med = win[win.len() / 2].max(0.5);
    let near = (y.saturating_sub(1)..=(y + 1).min(h - 1)).map(|v| r.diff[v]).fold(0.0, f32::max);
    near / med
}

/// The ratio a lattice's median boundary needs.
const LATTICE_RATIO: f32 = 3.0;

/// L: the page lattice. Pages of one height `p` with gutters of `g` rows put the boundaries at
/// k (p + g) - g .. k (p + g). For each page count n (2 to 60) and each gutter width the
/// candidates show (and 0), each boundary scores: covered by a gutter run (within 2 rows), any
/// score; else, gutterless, its `seam_ratio`. A lattice whose median boundary scores 3 or more
/// stands; the largest n wins (a lattice of n / 2 pages stands too, but leaves every other
/// boundary out; one of 2n puts half its boundaries mid-page, so its median fails), then the
/// higher median, then the wider gutter.
#[allow(clippy::type_complexity)]
fn lattice(r: &Rows, gut: &[(usize, usize)], h: usize) -> Option<(usize, usize, usize, Vec<(usize, usize)>, f32)> {
    let mut widths: Vec<usize> = vec![0];
    widths.extend(gut.iter().map(|&(s, e)| e - s));
    widths.sort_unstable();
    widths.dedup();
    let score = |b: (usize, usize)| {
        if gut.iter().any(|&(s, e)| s <= b.0 + 2 && e + 2 >= b.1) {
            f32::INFINITY
        } else if b.0 == b.1 {
            seam_ratio(r, b.0)
        } else {
            0.0
        }
    };
    let mut best: Option<(usize, usize, usize, Vec<(usize, usize)>, f32)> = None;
    for n in 2..=60usize {
        for &g in &widths {
            let Some(rest) = h.checked_sub((n - 1) * g) else { continue };
            let p = (rest + n / 2) / n;
            // the strip must hold n pages within a row of rounding a page
            if p == 0 || (n * p + (n - 1) * g).abs_diff(h) > n {
                continue;
            }
            let bounds: Vec<(usize, usize)> = (1..n).map(|k| (k * p + (k - 1) * g, k * (p + g))).collect();
            let mut scores: Vec<f32> = bounds.iter().map(|b| score(*b)).collect();
            scores.sort_by(f32::total_cmp);
            let med = scores[(scores.len() - 1) / 2];
            if med < LATTICE_RATIO {
                continue;
            }
            let better = match &best {
                None => true,
                Some((bn, _, bg, _, bm)) => (n, med, g) > (*bn, *bm, *bg),
            };
            if better {
                best = Some((n, p, g, bounds, med));
            }
        }
    }
    best
}

/// The known boundaries of bench/images/public-strips by file name: (first row, end row).
fn truth(name: &str, h: usize) -> Option<Vec<(usize, usize)>> {
    let (frame, gutter) = (1200, 40);
    let n = if name.starts_with("a-") {
        5
    } else if name.starts_with("b-") {
        10
    } else if name.starts_with("c-") {
        return Some((1..10).map(|k| (k * frame, k * frame)).collect());
    } else if name.starts_with("d-") {
        return Some(Vec::new());
    } else if name.starts_with("e-") {
        // run.sh's copy of c without its top 300 rows: a strip cut inside its first page
        return Some((0..9).map(|k| (900 + k * frame, 900 + k * frame)).collect());
    } else {
        return None;
    };
    assert_eq!(h, n * frame + (n - 1) * gutter, "{name}: not make-sets' layout");
    Some((1..n).map(|k| (k * frame + (k - 1) * gutter, k * (frame + gutter))).collect())
}

fn main() {
    for arg in std::env::args().skip(1) {
        let path = Path::new(&arg);
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let t = Instant::now();
        let img = image::open(path).unwrap_or_else(|e| panic!("{name}: {e}")).to_luma8();
        let decode_ms = t.elapsed().as_secs_f64() * 1000.0;
        let (w, h) = (img.width() as usize, img.height() as usize);
        let t = Instant::now();
        let r = rows(img.as_raw(), w, h);
        let gut = gutters(&r);
        let sea = seams(&r);
        let lat = lattice(&r, &gut, h);
        let mode = std::env::var("S30_MODE").unwrap_or_else(|_| "L".into());
        let (method, found): (String, Vec<(usize, usize)>) = match (mode.as_str(), &lat) {
            ("G", _) => ("G".into(), gut.clone()),
            ("S", _) => ("S".into(), sea.iter().map(|&y| (y, y)).collect()),
            (_, Some((n, p, g, b, med))) => {
                (format!("L {n} pages of {p} px, gutter {g}, median score {med:.1}"), b.clone())
            }
            // no lattice: the gutters as they are, else the seams
            (_, None) if !gut.is_empty() => ("L none, G".into(), gut.clone()),
            (_, None) => ("L none, S".into(), sea.iter().map(|&y| (y, y)).collect()),
        };
        let per = period(&found, h);
        let find_ms = t.elapsed().as_secs_f64() * 1000.0;
        let want = truth(&name, h);
        let (right, wrong, missed) = match &want {
            Some(want) => {
                // a boundary is right when it lies within 2 rows of a true one's band
                let hit = |f: &(usize, usize), t: &(usize, usize)| {
                    f.0 + 2 >= t.0 && f.1 <= t.1 + 2 && f.1 + 2 >= t.0 && f.0 <= t.1 + 2
                };
                let right = found.iter().filter(|f| want.iter().any(|t| hit(f, t))).count();
                let missed = want.iter().filter(|t| !found.iter().any(|f| hit(f, t))).count();
                (right.to_string(), (found.len() - right).to_string(), missed.to_string())
            }
            None => ("?".into(), "?".into(), "?".into()),
        };
        let truth_n = want.as_ref().map_or("?".into(), |t| t.len().to_string());
        let per = per.map_or("none".into(), |(p, even)| format!("{p} px{}", if even { ", even" } else { ", uneven" }));
        println!(
            "{name}: {w} x {h}, method {method}, {} boundaries ({truth_n} true): right {right}, false {wrong}, missed {missed}; page height {per}; decode {decode_ms:.1} ms, find {find_ms:.1} ms",
            found.len()
        );
        println!("  found: {found:?}");
        println!("  gutters {gut:?}; seams {sea:?}");
    }
}
