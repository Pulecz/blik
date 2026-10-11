//! Collage geometry (T-065, D-133, D-141, DESIGN 16): where N pictures go on the screen. Each layout is
//! a function from (the area, the pictures' aspect ratios, the gap) to one rectangle per picture, every
//! rectangle inside the area, none overlapping, each at its picture's aspect ratio. Toolkit-agnostic:
//! rectangles are [`Pane`]s in points.

use crate::compare::Pane;

/// Points between two pictures.
pub const GAP: f32 = 4.0;

/// The aspect ratio assumed for a picture whose size is not known yet (a camera's 3:2).
pub const UNKNOWN_ASPECT: f32 = 1.5;

/// A collage layout (the `v` key cycles `[collage] layouts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// Rows of equal height, each picture at its own aspect, no cropping (Flickr / Google Photos).
    Justified,
    /// Equal cells, each picture fit inside its cell.
    Grid,
    /// Equal-width columns, pictures at their own heights (Pinterest).
    Masonry,
    /// One large picture plus a strip of the next ones.
    Featured,
}

impl Layout {
    pub const ALL: [Layout; 4] = [
        Layout::Justified,
        Layout::Grid,
        Layout::Masonry,
        Layout::Featured,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Layout::Justified => "justified",
            Layout::Grid => "grid",
            Layout::Masonry => "masonry",
            Layout::Featured => "featured",
        }
    }

    pub fn from_name(s: &str) -> Option<Layout> {
        Layout::ALL.into_iter().find(|l| l.name() == s)
    }
}

/// One rectangle per aspect ratio in `aspects` (width / height), in the same order.
pub fn layout(kind: Layout, area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    let aspects: Vec<f32> = aspects.iter().map(|a| clean_aspect(*a)).collect();
    if aspects.is_empty() || area.w <= 0.0 || area.h <= 0.0 {
        return vec![Pane::new(area.x, area.y, 0.0, 0.0); aspects.len()];
    }
    match kind {
        Layout::Justified => justified(area, &aspects, gap),
        Layout::Grid => grid(area, &aspects, gap),
        Layout::Masonry => masonry(area, &aspects, gap),
        Layout::Featured => featured(area, &aspects, gap),
    }
}

fn clean_aspect(a: f32) -> f32 {
    if a.is_finite() && a > 0.0 {
        a.clamp(0.05, 20.0)
    } else {
        UNKNOWN_ASPECT
    }
}

/// `w` x `h` fit inside `cell`, centred.
fn fit_in(cell: Pane, aspect: f32) -> Pane {
    let (w, h) = if cell.w / cell.h.max(f32::MIN_POSITIVE) > aspect {
        (cell.h * aspect, cell.h)
    } else {
        (cell.w, cell.w / aspect)
    };
    Pane::new(
        cell.x + (cell.w - w) / 2.0,
        cell.y + (cell.h - h) / 2.0,
        w,
        h,
    )
}

fn covered(rects: &[Pane]) -> f32 {
    rects.iter().map(|r| r.w * r.h).sum()
}

/// The candidate that covers the most of the area.
fn best(candidates: impl Iterator<Item = Vec<Pane>>) -> Vec<Pane> {
    candidates
        .max_by(|a, b| covered(a).total_cmp(&covered(b)))
        .unwrap_or_default()
}

fn justified(area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    best((1..=aspects.len()).map(|rows| justified_rows(area, aspects, gap, rows)))
}

/// Split `aspects` into `rows` contiguous rows of about equal aspect sums.
fn split_rows(aspects: &[f32], rows: usize) -> Vec<std::ops::Range<usize>> {
    let total: f32 = aspects.iter().sum();
    let mut out = Vec::with_capacity(rows);
    let mut start = 0;
    let mut sum = 0.0;
    for (i, a) in aspects.iter().enumerate() {
        let left_rows = rows - out.len();
        let left_items = aspects.len() - i;
        let target = total * (out.len() + 1) as f32 / rows as f32;
        // Close the row before this picture when it would overshoot the target by more than it
        // undershoots, or when every remaining row needs one of the remaining pictures.
        if i > start
            && left_rows > 1
            && (left_items < left_rows || (sum + a - target) > (target - sum))
        {
            out.push(start..i);
            start = i;
        }
        sum += a;
    }
    out.push(start..aspects.len());
    out
}

fn justified_rows(area: Pane, aspects: &[f32], gap: f32, rows: usize) -> Vec<Pane> {
    let ranges = split_rows(aspects, rows);
    // Each row at the full width: height = (width - gaps) / sum of aspects.
    let heights: Vec<f32> = ranges
        .iter()
        .map(|r| {
            let gaps = gap * (r.len() as f32 - 1.0);
            (area.w - gaps).max(0.0) / aspects[r.clone()].iter().sum::<f32>()
        })
        .collect();
    let vgaps = gap * (ranges.len() as f32 - 1.0);
    let sum_h: f32 = heights.iter().sum();
    // Too tall: shrink every row by one factor (rows then narrower than the area, centred).
    let s = ((area.h - vgaps).max(0.0) / sum_h).min(1.0);
    let total_h = sum_h * s + vgaps;
    let mut y = area.y + (area.h - total_h) / 2.0;
    let mut out = vec![Pane::new(0.0, 0.0, 0.0, 0.0); aspects.len()];
    for (r, h) in ranges.iter().zip(heights) {
        let h = h * s;
        let row_w = aspects[r.clone()].iter().sum::<f32>() * h + gap * (r.len() as f32 - 1.0);
        let mut x = area.x + (area.w - row_w) / 2.0;
        for i in r.clone() {
            let w = aspects[i] * h;
            out[i] = Pane::new(x, y, w, h);
            x += w + gap;
        }
        y += h + gap;
    }
    out
}

fn grid(area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    let n = aspects.len();
    best((1..=n).map(|cols| {
        let rows = n.div_ceil(cols);
        let cw = (area.w - gap * (cols as f32 - 1.0)).max(0.0) / cols as f32;
        let ch = (area.h - gap * (rows as f32 - 1.0)).max(0.0) / rows as f32;
        aspects
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let (c, r) = (i % cols, i / cols);
                let cell = Pane::new(
                    area.x + c as f32 * (cw + gap),
                    area.y + r as f32 * (ch + gap),
                    cw,
                    ch,
                );
                fit_in(cell, *a)
            })
            .collect()
    }))
}

fn masonry(area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    best((1..=aspects.len()).map(|cols| masonry_cols(area, aspects, gap, cols)))
}

fn masonry_cols(area: Pane, aspects: &[f32], gap: f32, cols: usize) -> Vec<Pane> {
    // Each picture goes to the column that is shortest so far. Heights are width / aspect, so
    // the order of column heights does not depend on the width: assign by the sum of 1 / aspect.
    let mut col_of = Vec::with_capacity(aspects.len());
    let mut sums = vec![0.0f32; cols];
    let mut counts = vec![0usize; cols];
    for a in aspects {
        let c = (0..cols)
            .min_by(|x, y| sums[*x].total_cmp(&sums[*y]))
            .unwrap_or(0);
        col_of.push(c);
        sums[c] += 1.0 / a;
        counts[c] += 1;
    }
    let mut cw = (area.w - gap * (cols as f32 - 1.0)).max(0.0) / cols as f32;
    // The tallest column must fit: width * sum + gaps <= height.
    for c in 0..cols {
        if counts[c] > 0 {
            let room = (area.h - gap * (counts[c] as f32 - 1.0)).max(0.0);
            cw = cw.min(room / sums[c]);
        }
    }
    let total_w = cw * cols as f32 + gap * (cols as f32 - 1.0);
    let x0 = area.x + (area.w - total_w) / 2.0;
    let tallest = (0..cols)
        .filter(|c| counts[*c] > 0)
        .map(|c| cw * sums[c] + gap * (counts[c] as f32 - 1.0))
        .fold(0.0f32, f32::max);
    let y0 = area.y + (area.h - tallest) / 2.0;
    let mut ys = vec![y0; cols];
    aspects
        .iter()
        .zip(col_of)
        .map(|(a, c)| {
            let h = cw / a;
            let r = Pane::new(x0 + c as f32 * (cw + gap), ys[c], cw, h);
            ys[c] += h + gap;
            r
        })
        .collect()
}

fn featured(area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    if aspects.len() == 1 {
        return vec![fit_in(area, aspects[0])];
    }
    let rest = &aspects[1..];
    let landscape = area.w >= area.h;
    // The strip takes a share of the long side; the share that covers the most wins.
    best((3..=10).map(|tenths| {
        let share = tenths as f32 / 20.0; // 0.15 .. 0.5
        let (main, strip) = if landscape {
            let sw = (area.w * share).floor();
            (
                Pane::new(area.x, area.y, area.w - sw - gap, area.h),
                Pane::new(area.x + area.w - sw, area.y, sw, area.h),
            )
        } else {
            let sh = (area.h * share).floor();
            (
                Pane::new(area.x, area.y, area.w, area.h - sh - gap),
                Pane::new(area.x, area.y + area.h - sh, area.w, sh),
            )
        };
        let mut out = vec![fit_in(main, aspects[0])];
        out.extend(grid(strip, rest, gap));
        out
    }))
}

/// A direction for the cursor (up / down / left / right on the screen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// The rectangle the cursor moves to from `from` in `dir`: the nearest centre that lies that way, the
/// distance across the direction counting double. `None` at the edge.
pub fn neighbour(rects: &[Pane], from: usize, dir: Dir) -> Option<usize> {
    let centre = |r: &Pane| (r.x + r.w / 2.0, r.y + r.h / 2.0);
    let (fx, fy) = centre(rects.get(from)?);
    rects
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != from)
        .filter_map(|(i, r)| {
            let (x, y) = centre(r);
            let (along, across) = match dir {
                Dir::Up => (fy - y, x - fx),
                Dir::Down => (y - fy, x - fx),
                Dir::Left => (fx - x, y - fy),
                Dir::Right => (x - fx, y - fy),
            };
            (along > 1.0).then_some((i, along + 2.0 * across.abs()))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The page (a range of list positions) holding `pos`, pages of `count` from the list's start.
pub fn page_of(pos: usize, count: usize, len: usize) -> std::ops::Range<usize> {
    let count = count.max(1);
    let start = pos / count * count;
    start.min(len)..(start + count).min(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Pane = Pane {
        x: 10.0,
        y: 20.0,
        w: 3440.0,
        h: 1416.0,
    };

    fn mixes() -> Vec<Vec<f32>> {
        vec![
            vec![1.5],
            vec![1.5, 0.667],
            vec![1.5, 1.5, 0.667, 1.778, 1.0, 1.333],
            vec![
                4.0, 0.5, 1.5, 1.5, 0.75, 3.0, 1.0, 1.778, 0.562, 1.333, 2.0, 1.5,
            ],
            vec![6.0, 6.0, 5.0],
            vec![0.3, 0.4, 0.5, 0.35],
        ]
    }

    fn check(kind: Layout, area: Pane, aspects: &[f32]) {
        let rects = layout(kind, area, aspects, GAP);
        assert_eq!(rects.len(), aspects.len());
        let eps = 0.01;
        for (i, (r, a)) in rects.iter().zip(aspects).enumerate() {
            assert!(r.w > 1.0 && r.h > 1.0, "{kind:?} {i} empty: {r:?}");
            assert!(
                r.x >= area.x - eps
                    && r.y >= area.y - eps
                    && r.x + r.w <= area.x + area.w + eps
                    && r.y + r.h <= area.y + area.h + eps,
                "{kind:?} {i} outside: {r:?}"
            );
            assert!(
                (r.w - r.h * a).abs() <= 1.0,
                "{kind:?} {i} aspect {a} lost: {r:?}"
            );
            for (j, o) in rects.iter().enumerate().skip(i + 1) {
                let apart = r.x + r.w <= o.x + eps
                    || o.x + o.w <= r.x + eps
                    || r.y + r.h <= o.y + eps
                    || o.y + o.h <= r.y + eps;
                assert!(apart, "{kind:?} {i} and {j} overlap: {r:?} {o:?}");
            }
        }
    }

    #[test]
    fn every_layout_keeps_inside_apart_and_at_aspect() {
        let portrait = Pane::new(0.0, 0.0, 1080.0, 1920.0);
        for kind in Layout::ALL {
            for m in mixes() {
                check(kind, AREA, &m);
                check(kind, portrait, &m);
            }
        }
    }

    #[test]
    fn layouts_use_the_screen() {
        // Six camera pictures on a wide screen cover a good share of it in every layout.
        let six = [1.5; 6];
        for kind in Layout::ALL {
            let share = covered(&layout(kind, AREA, &six, GAP)) / (AREA.w * AREA.h);
            assert!(share > 0.4, "{kind:?} covers {share}");
        }
        // Justified fills rows edge to edge: one row of two 3:2 pictures on a 3:1 strip.
        let r = layout(
            Layout::Justified,
            Pane::new(0.0, 0.0, 3004.0, 1000.0),
            &[1.5, 1.5],
            4.0,
        );
        assert!(
            (r[0].h - 1000.0).abs() < 0.5 && (r[1].x + r[1].w - 3004.0).abs() < 0.5,
            "{r:?}"
        );
    }

    #[test]
    fn featured_puts_the_first_picture_largest() {
        let r = layout(Layout::Featured, AREA, &[1.5; 6], GAP);
        let first = r[0].w * r[0].h;
        assert!(r[1..].iter().all(|o| o.w * o.h < first), "{r:?}");
    }

    #[test]
    fn unknown_or_broken_aspects_are_a_camera_frame() {
        let r = layout(Layout::Grid, AREA, &[f32::NAN, 0.0, -1.0], GAP);
        for p in r {
            assert!((p.w / p.h - UNKNOWN_ASPECT).abs() < 0.01, "{p:?}");
        }
        assert!(layout(Layout::Grid, AREA, &[], GAP).is_empty());
    }

    #[test]
    fn names_round_trip() {
        for kind in Layout::ALL {
            assert_eq!(Layout::from_name(kind.name()), Some(kind));
        }
        assert_eq!(Layout::from_name("mosaic"), None);
    }

    #[test]
    fn the_cursor_moves_to_the_neighbour_that_way() {
        // A 3 x 2 grid of equal pictures: 0 1 2 / 3 4 5.
        let r = layout(Layout::Grid, AREA, &[1.5; 6], GAP);
        let cols = r.iter().filter(|p| (p.y - r[0].y).abs() < 1.0).count();
        assert_eq!(cols, 3, "{r:?}");
        assert_eq!(neighbour(&r, 0, Dir::Right), Some(1));
        assert_eq!(neighbour(&r, 1, Dir::Down), Some(4));
        assert_eq!(neighbour(&r, 4, Dir::Up), Some(1));
        assert_eq!(neighbour(&r, 3, Dir::Left), None);
        assert_eq!(neighbour(&r, 2, Dir::Up), None);
    }

    #[test]
    fn pages_are_contiguous_chunks() {
        assert_eq!(page_of(0, 6, 20), 0..6);
        assert_eq!(page_of(7, 6, 20), 6..12);
        assert_eq!(page_of(19, 6, 20), 18..20);
        assert_eq!(page_of(3, 0, 5), 3..4);
    }
}
