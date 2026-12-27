//! Collage geometry (T-065, D-133, D-141, DESIGN 16): where N pictures go on the screen. Each layout is
//! a function from (the area, the pictures' aspect ratios, the gap) to one rectangle per picture, every
//! rectangle inside the area, none overlapping, each at its picture's aspect ratio. Toolkit-agnostic:
//! rectangles are [`Pane`]s in points.

use crate::compare::Pane;
use crate::mosaic::mosaic;

/// Points between two pictures.
pub const GAP: f32 = 4.0;

/// The aspect ratio assumed for a picture whose size is not known yet (a camera's 3:2).
pub const UNKNOWN_ASPECT: f32 = 1.5;

/// The shape the video tiles' `centre` and `best` cells are made for (the controller's `TileAspect`,
/// D-229): most videos are 16:9; another shape is fit inside its cell.
pub const TILE_ASPECT: f32 = 16.0 / 9.0;

/// A collage layout (the `v` key cycles `[collage] layouts`; alt+l the tiles', D-229).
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
    /// Video tiles (T-170, D-229, the controller's template): #2 in the middle at twice a side's width, #1
    /// left top, #3 right top, then down the sides.
    Centre,
    /// Video tiles (T-170, D-229, the controller's `TileLayout`): of the grids and one big with the
    /// rest stacked beside it, the layout whose smallest tile is biggest.
    Best,
    /// Video tiles (T-604, D-497): packed at their own shapes with no black between them, the first ones
    /// large (`mosaic.rs`).
    Mosaic,
}

impl Layout {
    /// The picture collage's layouts (its `[collage] layouts`).
    pub const ALL: [Layout; 4] = [
        Layout::Justified,
        Layout::Grid,
        Layout::Masonry,
        Layout::Featured,
    ];

    /// The video tiles' layouts, in alt+l's order (`--tiles=LAYOUT`, `[video] tiles_layout`, D-229).
    pub const TILES: [Layout; 4] = [Layout::Grid, Layout::Centre, Layout::Best, Layout::Mosaic];

    const EVERY: [Layout; 7] = [
        Layout::Justified,
        Layout::Grid,
        Layout::Masonry,
        Layout::Featured,
        Layout::Centre,
        Layout::Best,
        Layout::Mosaic,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Layout::Justified => "justified",
            Layout::Grid => "grid",
            Layout::Masonry => "masonry",
            Layout::Featured => "featured",
            Layout::Centre => "centre",
            Layout::Best => "best",
            Layout::Mosaic => "mosaic",
        }
    }

    /// Any layout by its name; the callers keep to their own list ([`Layout::ALL`], [`Layout::TILES`]).
    pub fn from_name(s: &str) -> Option<Layout> {
        Layout::EVERY.into_iter().find(|l| l.name() == s)
    }

    /// The next tile layout after this one (alt+l); a picture layout starts the cycle at `grid`.
    pub fn next_tile_layout(self) -> Layout {
        let i = Layout::TILES.iter().position(|l| *l == self);
        i.map_or(Layout::Grid, |i| {
            Layout::TILES[(i + 1) % Layout::TILES.len()]
        })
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
        Layout::Centre => centre(area, &aspects, gap),
        Layout::Best => best_tiles(area, &aspects, gap),
        Layout::Mosaic => mosaic(area, area, &aspects, gap),
    }
}

/// [`layout`] in `area`, its arrangement (how many columns or rows, one big or not) chosen for `room`
/// (T-525): the tiles pass the area their bar leaves, so they keep their places when it hides.
/// Only the tile layouts that choose ([`Layout::Grid`], [`Layout::Best`], [`Layout::Mosaic`]) read `room`.
pub fn layout_chosen_in(
    kind: Layout,
    room: Pane,
    area: Pane,
    aspects: &[f32],
    gap: f32,
) -> Vec<Pane> {
    let clean: Vec<f32> = aspects.iter().map(|a| clean_aspect(*a)).collect();
    let empty = |p: Pane| p.w <= 0.0 || p.h <= 0.0;
    if !clean.is_empty() && room != area && !empty(room) && !empty(area) {
        let kept = match kind {
            Layout::Grid => Some(grid_cols(area, &clean, gap, grid_choice(room, &clean, gap))),
            Layout::Best => best_choice(room, &clean, gap)
                .and_then(|c| best_cells(area, clean.len(), c, gap))
                .map(|cells| fit_cells(&cells, &clean)),
            Layout::Mosaic => Some(mosaic(room, area, &clean, gap)),
            _ => None,
        };
        if let Some(rects) = kept {
            return rects;
        }
    }
    layout(kind, area, aspects, gap)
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
    grid_cols(area, aspects, gap, grid_choice(area, aspects, gap))
}

/// The number of columns that covers the most of `area`.
fn grid_choice(area: Pane, aspects: &[f32], gap: f32) -> usize {
    (1..=aspects.len())
        .map(|cols| (cols, covered(&grid_cols(area, aspects, gap, cols))))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(1, |(cols, _)| cols)
}

fn grid_cols(area: Pane, aspects: &[f32], gap: f32, cols: usize) -> Vec<Pane> {
    let rows = aspects.len().div_ceil(cols);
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

/// The biggest `aspect`-shaped size inside `w` x `h`.
fn fit_size(w: f32, h: f32, aspect: f32) -> (f32, f32) {
    let (w, h) = (w.max(0.0), h.max(0.0));
    if w / aspect <= h {
        (w, w / aspect)
    } else {
        (h * aspect, h)
    }
}

/// The videos fit inside their cells, in order.
fn fit_cells(cells: &[Pane], aspects: &[f32]) -> Vec<Pane> {
    cells
        .iter()
        .zip(aspects)
        .map(|(c, a)| fit_in(*c, *a))
        .collect()
}

/// `centre` (D-229, the controller's `centreLayout`): the second tile in the middle at twice a side
/// tile's width, vertically centred; the first at the left top, the third at the right top, then down
/// the sides in turn (4 under 1, 5 under 3, 6 under 4, ...). A side cell is a quarter of the width, or
/// less when its column holds more rows; the whole is centred across the area. Cells are 16:9
/// ([`TILE_ASPECT`]).
fn centre(area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    let n = aspects.len();
    if n == 1 {
        return vec![fit_in(area, aspects[0])];
    }
    let rows = n / 2; // the left column: 1, 4, 6, ... (n = 2: 1 row; n = 7: 3)
    let cols_gaps = if n >= 3 { 2.0 } else { 1.0 };
    let (sw, sh) = fit_size(
        (area.w - gap * cols_gaps) / 4.0,
        (area.h - gap * (rows as f32 - 1.0)) / rows as f32,
        TILE_ASPECT,
    );
    let (cw, ch) = fit_size(2.0 * sw, area.h, TILE_ASPECT);
    let total = sw + gap + cw + if n >= 3 { gap + sw } else { 0.0 };
    let x0 = area.x + (area.w - total) / 2.0;
    let mut cells = vec![Pane::new(0.0, 0.0, 0.0, 0.0); n];
    cells[1] = Pane::new(x0 + sw + gap, area.y + (area.h - ch) / 2.0, cw, ch);
    let (mut left, mut right) = (0.0f32, 0.0f32);
    for (i, cell) in cells.iter_mut().enumerate() {
        if i == 1 {
            continue;
        }
        if i == 0 || (i >= 3 && i % 2 == 1) {
            *cell = Pane::new(x0, area.y + left * (sh + gap), sw, sh);
            left += 1.0;
        } else {
            *cell = Pane::new(
                x0 + sw + gap + cw + gap,
                area.y + right * (sh + gap),
                sw,
                sh,
            );
            right += 1.0;
        }
    }
    fit_cells(&cells, aspects)
}

/// `rows` rows of equal 16:9 cells, `ceil(n / rows)` a row, a shorter last row centred; `None` when a row
/// would be empty (the controller's `gridLayout`).
fn tile_grid(area: Pane, n: usize, rows: usize, gap: f32) -> Option<Vec<Pane>> {
    let cols = n.div_ceil(rows);
    if (rows - 1) * cols >= n {
        return None;
    }
    let (w, h) = fit_size(
        (area.w - gap * (cols as f32 - 1.0)) / cols as f32,
        (area.h - gap * (rows as f32 - 1.0)) / rows as f32,
        TILE_ASPECT,
    );
    let top = area.y + (area.h - (rows as f32 * h + gap * (rows as f32 - 1.0))) / 2.0;
    let mut cells = Vec::with_capacity(n);
    for r in 0..rows {
        let in_row = cols.min(n - r * cols);
        let left = area.x + (area.w - (in_row as f32 * w + gap * (in_row as f32 - 1.0))) / 2.0;
        for c in 0..in_row {
            cells.push(Pane::new(
                left + c as f32 * (w + gap),
                top + r as f32 * (h + gap),
                w,
                h,
            ));
        }
    }
    Some(cells)
}

/// One big 16:9 cell on the left and the other n - 1 stacked on its right, each as tall as the area
/// allows; `None` when the big one would not be wider than the small ones (the controller's
/// `bigLayout`).
fn tile_big(area: Pane, n: usize, gap: f32) -> Option<Vec<Pane>> {
    let k = n - 1;
    let (sw, sh) = fit_size(
        area.w,
        (area.h - gap * (k as f32 - 1.0)) / k as f32,
        TILE_ASPECT,
    );
    let (bw, bh) = fit_size(area.w - sw - gap, area.h, TILE_ASPECT);
    if bw <= sw {
        return None;
    }
    let left = area.x + (area.w - bw - gap - sw) / 2.0;
    let top = area.y + (area.h - (k as f32 * sh + gap * (k as f32 - 1.0))) / 2.0;
    let mut cells = vec![Pane::new(left, area.y + (area.h - bh) / 2.0, bw, bh)];
    cells.extend((0..k).map(|i| Pane::new(left + bw + gap, top + i as f32 * (sh + gap), sw, sh)));
    Some(cells)
}

/// `best` (D-229, the controller's `TileLayout`): of the grids (1 to n rows) and, from three tiles,
/// the one big with the rest stacked beside it, the layout whose smallest video is biggest; on a tie
/// (within a square point) the one that covers the most. The first tile takes the big place.
fn best_tiles(area: Pane, aspects: &[f32], gap: f32) -> Vec<Pane> {
    best_choice(area, aspects, gap)
        .and_then(|c| best_cells(area, aspects.len(), c, gap))
        .map(|cells| fit_cells(&cells, aspects))
        .unwrap_or_default()
}

/// One arrangement `best` chooses between.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Arrangement {
    Rows(usize),
    OneBig,
}

fn best_cells(area: Pane, n: usize, a: Arrangement, gap: f32) -> Option<Vec<Pane>> {
    match a {
        Arrangement::Rows(rows) => tile_grid(area, n, rows, gap),
        Arrangement::OneBig => (n >= 3).then(|| tile_big(area, n, gap)).flatten(),
    }
}

fn best_choice(area: Pane, aspects: &[f32], gap: f32) -> Option<Arrangement> {
    let n = aspects.len();
    let smallest = |r: &[Pane]| r.iter().map(|p| p.w * p.h).fold(f32::INFINITY, f32::min);
    let mut best: Option<(f32, f32, Arrangement)> = None;
    for a in (1..=n).map(Arrangement::Rows).chain([Arrangement::OneBig]) {
        let Some(cells) = best_cells(area, n, a, gap) else {
            continue;
        };
        let rects = fit_cells(&cells, aspects);
        let (lo, sum) = (smallest(&rects), covered(&rects));
        let better = match &best {
            None => true,
            Some((blo, bsum, _)) => lo > blo + 1.0 || ((lo - blo).abs() <= 1.0 && sum > *bsum),
        };
        if better {
            best = Some((lo, sum, a));
        }
    }
    best.map(|b| b.2)
}

/// The big tile's shares of the width alt+] and alt+[ step through (T-226, D-276).
pub const BIG_SHARES: [f32; 5] = [1.0 / 2.0, 3.0 / 5.0, 2.0 / 3.0, 3.0 / 4.0, 4.0 / 5.0];

/// The first video in a big cell on the left at `share` of the width, the others stacked in the column
/// beside it, each fit inside its cell (T-226, D-276).
pub fn big_share(area: Pane, aspects: &[f32], share: f32, gap: f32) -> Vec<Pane> {
    let aspects: Vec<f32> = aspects.iter().map(|a| clean_aspect(*a)).collect();
    let n = aspects.len();
    if n == 0 || area.w <= 0.0 || area.h <= 0.0 {
        return vec![Pane::new(area.x, area.y, 0.0, 0.0); n];
    }
    if n == 1 {
        return vec![fit_in(area, aspects[0])];
    }
    let bw = ((area.w - gap) * share.clamp(0.1, 0.95)).floor();
    let cw = area.w - gap - bw;
    let k = n - 1;
    let ch = (area.h - gap * (k as f32 - 1.0)) / k as f32;
    let mut cells = vec![Pane::new(area.x, area.y, bw, area.h)];
    cells.extend(
        (0..k).map(|i| Pane::new(area.x + bw + gap, area.y + i as f32 * (ch + gap), cw, ch)),
    );
    fit_cells(&cells, &aspects)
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

/// The collage's video cells that play (T-209, D-262): the cursor's cell first when it holds a video,
/// then the other video cells in page order, at most `cap`. `videos[i]` tells whether cell `i` holds a
/// video; the result is in page order. The rest of the video cells show a still frame.
pub fn playing_cells(videos: &[bool], cursor: Option<usize>, cap: usize) -> Vec<usize> {
    let mut out: Vec<usize> = cursor
        .filter(|c| videos.get(*c).copied().unwrap_or(false))
        .into_iter()
        .take(cap)
        .collect();
    for (i, v) in videos.iter().enumerate() {
        if out.len() >= cap {
            break;
        }
        if *v && !out.contains(&i) {
            out.push(i);
        }
    }
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_share_puts_the_first_video_large_beside_a_column_of_the_rest() {
        let area = Pane::new(0.0, 0.0, 1600.0, 900.0);
        let aspects = [16.0 / 9.0; 3];
        for share in BIG_SHARES {
            let r = big_share(area, &aspects, share, 4.0);
            assert_eq!(r.len(), 3);
            // the big one is wider than the others and within its share; the column is on its right
            assert!(
                r[0].w <= (1600.0 - 4.0) * share + 0.5,
                "{share}: {:?}",
                r[0]
            );
            assert!(r[0].w > r[1].w && r[1].w == r[2].w, "{share}: {r:?}");
            assert!(
                r[1].x >= r[0].x + r[0].w && r[2].y > r[1].y,
                "{share}: {r:?}"
            );
        }
        // a larger share, a larger big tile
        let w = |s: f32| big_share(area, &aspects, s, 4.0)[0].w;
        assert!(w(BIG_SHARES[0]) < w(BIG_SHARES[2]) && w(BIG_SHARES[2]) < w(BIG_SHARES[4]));
        // one video takes the area, none gives none
        assert_eq!(big_share(area, &aspects[..1], 0.5, 4.0).len(), 1);
        assert!(big_share(area, &[], 0.5, 4.0).is_empty());
    }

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
        for kind in Layout::EVERY {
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
        for kind in Layout::EVERY {
            assert_eq!(Layout::from_name(kind.name()), Some(kind));
        }
        assert_eq!(Layout::from_name("wall"), None);
        // alt+l's cycle (D-229)
        assert_eq!(Layout::Grid.next_tile_layout(), Layout::Centre);
        assert_eq!(Layout::Centre.next_tile_layout(), Layout::Best);
        assert_eq!(Layout::Best.next_tile_layout(), Layout::Mosaic);
        assert_eq!(Layout::Mosaic.next_tile_layout(), Layout::Grid);
        assert_eq!(Layout::Masonry.next_tile_layout(), Layout::Grid);
    }

    /// The controller's screen and its windows' shape, no gap: its own table tests' numbers
    /// (`internal/mpv/tile.go`).
    const WIDE: Pane = Pane {
        x: 0.0,
        y: 0.0,
        w: 3440.0,
        h: 1440.0,
    };

    fn hd(n: usize) -> Vec<f32> {
        vec![TILE_ASPECT; n]
    }

    /// x, y, w, h within a point of the expected (the controller floors to whole pixels).
    fn near(r: Pane, x: f32, y: f32, w: f32, h: f32) {
        assert!(
            (r.x - x).abs() <= 1.0
                && (r.y - y).abs() <= 1.0
                && (r.w - w).abs() <= 1.0
                && (r.h - h).abs() <= 1.0,
            "{r:?} is not {x},{y} {w}x{h}"
        );
    }

    #[test]
    fn the_tiles_keep_their_places_when_the_bar_hides() {
        // T-525: two 16:9 tiles at 1400 x 800, the bar 36 at the bottom, the outline 2 at each edge
        let bar = Pane::new(2.0, 2.0, 1396.0, 760.0);
        let whole = Pane::new(2.0, 2.0, 1396.0, 796.0);
        let beside = |r: &[Pane]| r[1].x > r[0].x + r[0].w - 1.0;
        for kind in [Layout::Grid, Layout::Best] {
            // each area on its own picks another arrangement: that was the jump
            assert!(beside(&layout(kind, bar, &hd(2), GAP)), "{kind:?}");
            assert!(!beside(&layout(kind, whole, &hd(2), GAP)), "{kind:?}");
            let r = layout_chosen_in(kind, bar, whole, &hd(2), GAP);
            assert!(beside(&r), "{kind:?}: {r:?}");
            // a window made taller picks the biggest again
            let tall = |h| Pane::new(2.0, 2.0, 1396.0, h);
            let r = layout_chosen_in(kind, tall(1000.0), tall(1036.0), &hd(2), GAP);
            assert_eq!(r, layout(kind, tall(1036.0), &hd(2), GAP), "{kind:?}");
            assert!(!beside(&r), "{kind:?}");
        }
        // every tile layout and count, the bar at each edge: inside the area, and the plain layout
        // where both areas agree
        for kind in Layout::TILES {
            for n in 1..=12 {
                for room in [bar, Pane::new(38.0, 2.0, 1360.0, 796.0)] {
                    let r = layout_chosen_in(kind, room, whole, &hd(n), GAP);
                    assert_eq!(r.len(), n);
                    assert!(r.iter().all(|p| p.w > 0.0
                        && p.x >= whole.x - 0.01
                        && p.y >= whole.y - 0.01
                        && p.x + p.w <= whole.x + whole.w + 0.01
                        && p.y + p.h <= whole.y + whole.h + 0.01));
                }
                assert_eq!(
                    layout_chosen_in(kind, whole, whole, &hd(n), GAP),
                    layout(kind, whole, &hd(n), GAP)
                );
            }
        }
    }

    #[test]
    fn best_matches_the_controllers_one_big_and_two_stacked() {
        // three 16:9 on 3440x1440: one 2160x1215 and two 1280x720 beside it (the media library
        // organizer's D-224)
        let r = layout(Layout::Best, WIDE, &hd(3), 0.0);
        near(r[0], 0.0, 112.5, 2160.0, 1215.0);
        near(r[1], 2160.0, 0.0, 1280.0, 720.0);
        near(r[2], 2160.0, 720.0, 1280.0, 720.0);
        // two: side by side at half the width each (one big needs three)
        let r = layout(Layout::Best, WIDE, &hd(2), 0.0);
        near(r[0], 0.0, 236.25, 1720.0, 967.5);
        near(r[1], 1720.0, 236.25, 1720.0, 967.5);
    }

    #[test]
    fn best_gives_the_oldest_tile_the_big_place() {
        for n in 2..=9 {
            let r = layout(Layout::Best, WIDE, &hd(n), GAP);
            let first = r[0].w * r[0].h;
            assert!(r.iter().all(|o| o.w * o.h <= first + 1.0), "{n}: {r:?}");
        }
    }

    #[test]
    fn centre_matches_the_controllers_numbers() {
        // three: 860x483, 1720x967, 860x483 (the media library organizer's T-586, whole pixels)
        let r = layout(Layout::Centre, WIDE, &hd(3), 0.0);
        near(r[0], 0.0, 0.0, 860.0, 483.75);
        near(r[1], 860.0, 236.25, 1720.0, 967.5);
        near(r[2], 2580.0, 0.0, 860.0, 483.75);
        // seven: side tiles 853x480, three down each side (1, 4, 6 left; 3, 5, 7 right)
        let r = layout(Layout::Centre, WIDE, &hd(7), 0.0);
        for i in [0, 2, 3, 4, 5, 6] {
            near(r[i], r[i].x, r[i].y, 853.33, 480.0);
        }
        // the whole (3413 wide) centred across the 3440
        let x0 = r[0].x;
        assert!((x0 - 13.33).abs() <= 1.0, "{r:?}");
        near(r[1], x0 + 853.33, 240.0, 1706.67, 960.0);
        let lefts: Vec<usize> = (0..7).filter(|i| (r[*i].x - x0).abs() < 1.0).collect();
        assert_eq!(lefts, vec![0, 3, 5], "{r:?}");
        near(r[3], x0, 480.0, 853.33, 480.0);
    }

    #[test]
    fn centre_keeps_going_down_the_sides_past_seven() {
        for n in [8, 9] {
            let r = layout(Layout::Centre, WIDE, &hd(n), GAP);
            let x0 = r[0].x;
            let left = r.iter().filter(|p| (p.x - x0).abs() < 1.0).count();
            assert_eq!(left, 4, "{n}: {r:?}");
            let middle = r[1].w * r[1].h;
            assert!(r.iter().all(|o| o.w * o.h <= middle + 1.0), "{n}: {r:?}");
        }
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

    #[test]
    fn playing_cells_take_the_cursor_first_then_the_page_order_up_to_the_cap() {
        let v = [true, false, true, true, true, true, true, true, true, false];
        // eight videos, cap 6: the first six in page order
        assert_eq!(playing_cells(&v, Some(1), 6), vec![0, 2, 3, 4, 5, 6]);
        // the cursor on the eighth video: it plays, the sixth in page order makes room
        assert_eq!(playing_cells(&v, Some(8), 6), vec![0, 2, 3, 4, 5, 8]);
        // a picture under the cursor changes nothing
        assert_eq!(playing_cells(&v, Some(9), 6), vec![0, 2, 3, 4, 5, 6]);
        // fewer videos than the cap: all of them
        assert_eq!(playing_cells(&[false, true, true], None, 6), vec![1, 2]);
        // no videos, a cap of 0, a cursor past the cells
        assert!(playing_cells(&[false, false], Some(0), 6).is_empty());
        assert!(playing_cells(&v, Some(0), 0).is_empty());
        assert_eq!(playing_cells(&[true], Some(5), 6), vec![0]);
    }
}
