//! Where the grid's cells sit (D-421, DESIGN 46.2): plain arithmetic in points from the list's top left
//! corner, no window in it. Drawing, clicks, the arrow keys and the zoom's anchor all ask one [`Layout`],
//! so they cannot disagree. Two shapes: [`Layout::even`], every cell the folder's shape, and
//! [`Layout::rows`], rows filled to the edge with each picture's own shape.

use std::ops::Range;

/// Kept free at the right for the vertical scroll bar.
pub const SCROLLBAR_W: f32 = 16.0;
/// Padding inside a cell around its picture.
pub const INSET: f32 = 6.0;
/// The most a gap between two columns grows to, as a share of the cell: a grid of two or three large
/// columns keeps the rest at its sides instead of tearing the columns apart.
const GAP_MOST: f32 = 0.25;
/// A folder's shape stays inside these (height over width), and a cell's in a filled row inside the others (width
/// over height): a panorama or a long screenshot is fitted into its cell. Its own cell would be a line, or
/// longer than its thumbnail.
const SHAPE: (f32, f32) = (0.5, 2.0);
const RATIO: (f32, f32) = (0.4, 2.5);
/// A short row of a closed part is drawn at most this much taller than the others.
const TALLEST: f32 = 1.6;

/// One cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// The shape of a folder: the geometric mean of its pictures' height over width, so as many portraits as
/// landscapes make a square. `None` without a picture that has a size.
pub fn shape_of(sizes: impl IntoIterator<Item = (u32, u32)>) -> Option<f32> {
    let (mut sum, mut n) = (0.0f64, 0u32);
    for (w, h) in sizes {
        if w > 0 && h > 0 {
            sum += (f64::from(h) / f64::from(w)).ln();
            n += 1;
        }
    }
    (n > 0).then(|| ((sum / f64::from(n)).exp() as f32).clamp(SHAPE.0, SHAPE.1))
}

/// A cell of the folder's `shape` whose longer side is `side`, in whole points. The shape is the picture's,
/// inside the cell's padding.
pub fn cell_size(side: f32, shape: f32) -> (f32, f32) {
    let inner = side - 2.0 * INSET;
    let (w, h) = if shape <= 1.0 {
        (inner, inner * shape)
    } else {
        (inner / shape, inner)
    };
    ((w + 2.0 * INSET).round(), (h + 2.0 * INSET).round())
}

/// Where the even grid's columns sit (T-442): the width left over by whole cells goes into the gaps between
/// them, the same margin at both sides. The scroll bar draws in the right one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Columns {
    pub n: usize,
    pub pitch: f32,
    cell: f32,
    left: f32,
}

impl Columns {
    /// As many whole columns of `cell` as `avail_w` holds beside the scroll bar's reserve.
    pub fn new(avail_w: f32, cell: f32) -> Columns {
        let n = (((avail_w - SCROLLBAR_W) / cell).floor() as usize).max(1);
        let gaps = (n - 1) as f32;
        let spare = (avail_w - SCROLLBAR_W - n as f32 * cell).max(0.0);
        let gap = if n > 1 {
            (spare / gaps).min(cell * GAP_MOST)
        } else {
            0.0
        };
        Columns {
            n,
            pitch: cell + gap,
            cell,
            left: ((avail_w - n as f32 * cell - gaps * gap) / 2.0).max(0.0),
        }
    }

    /// Column `col`'s left edge, on a whole point: a thumbnail between two would blur.
    fn x(&self, col: usize) -> f32 {
        (self.left + col as f32 * self.pitch).round()
    }

    /// The column at `x`: a gap's halves are its neighbours', and as much of a margin is the outer
    /// column's; None further out.
    fn at(&self, x: f32) -> Option<usize> {
        let reach = ((self.pitch - self.cell) / 2.0).max(SCROLLBAR_W / 2.0);
        let last = self.x(self.n - 1) + self.cell;
        (x >= self.x(0) - reach && x <= last + reach).then(|| self.near(x))
    }

    /// The column nearest to `x`.
    fn near(&self, x: f32) -> usize {
        let col = (x - self.left + (self.pitch - self.cell) / 2.0) / self.pitch;
        (col.max(0.0) as usize).min(self.n - 1)
    }
}

/// One filled row: its first picture, its top and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    first: usize,
    y: f32,
    h: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Even {
        columns: Columns,
        h: f32,
    },
    Rows {
        rows: Vec<Row>,
        /// Each cell's left edge and width.
        cells: Vec<(f32, f32)>,
        /// Each picture's width over height, as this layout took it.
        ratios: Vec<f32>,
        width: f32,
        target: f32,
        foot: f32,
        /// Rows were kept though a size in them is known better now.
        held: bool,
    },
}

/// How large the cells are: the picture's longer side, the folder's shape (height over width), and the height
/// under each picture for its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    pub side: f32,
    pub shape: f32,
    pub foot: f32,
}

/// Where every cell of a list sits.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// How many cells.
    n: usize,
    kind: Kind,
    /// The first picture of each cell and the list's end, once pictures share one (a folded burst, T-463); empty
    /// while every picture has its own.
    firsts: Vec<usize>,
}

impl Default for Layout {
    /// An empty list.
    fn default() -> Layout {
        let cell = Cell {
            side: 2.0 * INSET,
            shape: 1.0,
            foot: 0.0,
        };
        Layout::even(0, 0.0, cell)
    }
}

impl Layout {
    /// `n` cells of the folder's shape across `avail_w`.
    pub fn even(n: usize, avail_w: f32, cell: Cell) -> Layout {
        let (w, h) = cell_size(cell.side, cell.shape);
        let h = h + cell.foot;
        let columns = Columns::new(avail_w, w);
        Layout {
            n,
            kind: Kind::Even { columns, h },
            firsts: Vec::new(),
        }
    }

    /// `n` lines `h` high across `avail_w`, a picture each: the details list (T-613).
    pub fn lines(n: usize, avail_w: f32, h: f32) -> Layout {
        let w = (avail_w - SCROLLBAR_W).max(1.0);
        let columns = Columns {
            n: 1,
            pitch: w,
            cell: w,
            left: 0.0,
        };
        Layout {
            n,
            kind: Kind::Even { columns, h },
            firsts: Vec::new(),
        }
    }

    /// The same cells, cell `c` for the pictures from `firsts[c]` up to the next cell's; the list's end stands
    /// last. Every place, row and step is told by pictures all the same.
    pub fn shared(mut self, firsts: Vec<usize>) -> Layout {
        debug_assert!(firsts.is_empty() || firsts.len() == self.n + 1);
        self.firsts = firsts;
        self
    }

    /// Whether some cell has more than one picture.
    pub fn shares(&self) -> bool {
        !self.firsts.is_empty()
    }

    /// The cell that shows picture `idx`; the number of cells past the last one.
    fn cell_of(&self, idx: usize) -> usize {
        if self.firsts.is_empty() {
            return idx;
        }
        self.firsts.partition_point(|f| *f <= idx).saturating_sub(1)
    }

    /// The first picture of `cell`; the list's end past the last one.
    fn first_of(&self, cell: usize) -> usize {
        if self.firsts.is_empty() {
            return cell;
        }
        self.firsts[cell.min(self.n)]
    }

    /// All pictures of the cell that shows `idx`.
    pub fn members(&self, idx: usize) -> Range<usize> {
        let cell = self.cell_of(idx);
        self.first_of(cell)..self.first_of(cell + 1)
    }

    /// The first picture of each cell that shows one of `pictures`.
    pub fn cells(&self, pictures: Range<usize>) -> impl Iterator<Item = usize> + '_ {
        let cells = match pictures.is_empty() {
            true => 0..0,
            false => self.cell_of(pictures.start)..self.cell_of(pictures.end - 1) + 1,
        };
        cells.map(|c| self.first_of(c))
    }

    /// The picture `by` cells from `idx`'s, stopping at the ends.
    pub fn beside(&self, idx: usize, by: isize) -> usize {
        let last = self.n.saturating_sub(1) as isize;
        self.first_of((self.cell_of(idx) as isize + by).clamp(0, last) as usize)
    }

    /// Rows filled across `avail_w`, each picture in its own shape (`ratios`, width over height), about as high
    /// as the folder's cells. From `old`, a layout of the same width and size, everything in
    /// front of the first picture that changed stays, and so do the rows that hold `keep` (what is on
    /// screen), whatever was read about them since. `ratios` has one for each cell; `keep` names pictures.
    pub fn rows(
        ratios: &[f32],
        avail_w: f32,
        cell: Cell,
        old: Option<(&Layout, Range<usize>)>,
    ) -> Layout {
        let width = (avail_w - SCROLLBAR_W).max(1.0).floor();
        let target = cell_size(cell.side, cell.shape).1 - 2.0 * INSET;
        let foot = cell.foot;
        let ratios: Vec<f32> = ratios.iter().map(|r| r.clamp(RATIO.0, RATIO.1)).collect();
        let mut out = Filler {
            width,
            target,
            foot,
            rows: Vec::new(),
            cells: Vec::with_capacity(ratios.len()),
            y: 0.0,
        };
        let same = old.and_then(|(o, keep)| match &o.kind {
            Kind::Rows {
                rows,
                ratios: was,
                width: w,
                target: t,
                foot: f,
                ..
            } if (*w, *t, *f) == (width, target, foot) => Some((o, rows, was, keep)),
            _ => None,
        });
        let mut used = ratios.clone();
        let mut late = false;
        if let Some((o, rows, was, keep)) = same {
            let changed = was.iter().zip(&ratios).position(|(a, b)| a != b);
            let changed = changed.unwrap_or(was.len().min(ratios.len()));
            // whole rows before the first change; the last one of a list is never one of them (it may fill)
            let mut head =
                rows.partition_point(|r| r.first <= changed) - usize::from(!rows.is_empty());
            head = head.min(rows.len().saturating_sub(1));
            for r in 0..head {
                out.copy(o, r);
            }
            // on screen, as long as the same pictures are there
            let keep = o.cell_of(keep.start).min(was.len())..o.cell_of(keep.end).min(was.len());
            if was.len() == ratios.len() && !keep.is_empty() {
                let (a, b) = (o.cell_row(keep.start), o.cell_row(keep.end - 1) + 1);
                if a >= head {
                    out.fill(&ratios, out.cells.len()..o.row_cells(a).start, true);
                }
                for r in a.max(head)..b {
                    out.copy(o, r);
                }
                let held = o.row_cells(a).start..out.cells.len();
                late = used[held.clone()] != was[held.clone()];
                used[held.clone()].copy_from_slice(&was[held]);
            }
        }
        let from = out.cells.len();
        out.fill(&ratios, from..ratios.len(), false);
        Layout {
            n: ratios.len(),
            kind: Kind::Rows {
                rows: out.rows,
                cells: out.cells,
                ratios: used,
                width,
                target,
                foot,
                held: late,
            },
            firsts: Vec::new(),
        }
    }

    /// How many cells.
    pub fn len(&self) -> usize {
        self.n
    }

    /// Whether rows were kept for being on screen though a size in them is known better by now: to be laid
    /// out again once they are off it.
    pub fn held(&self) -> bool {
        matches!(self.kind, Kind::Rows { held: true, .. })
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// The even grid's columns; none for filled rows.
    pub fn columns(&self) -> Option<Columns> {
        match &self.kind {
            Kind::Even { columns, .. } => Some(*columns),
            Kind::Rows { .. } => None,
        }
    }

    pub fn row_count(&self) -> usize {
        match &self.kind {
            Kind::Even { columns, .. } => self.n.div_ceil(columns.n),
            Kind::Rows { rows, .. } => rows.len(),
        }
    }

    /// The whole list's height.
    pub fn height(&self) -> f32 {
        self.row_count().checked_sub(1).map_or(0.0, |r| {
            let (y, h) = self.row_place(r);
            y + h
        })
    }

    /// The row that holds picture `idx`.
    pub fn row_of(&self, idx: usize) -> usize {
        self.cell_row(self.cell_of(idx))
    }

    fn cell_row(&self, cell: usize) -> usize {
        match &self.kind {
            Kind::Even { columns, .. } => cell / columns.n,
            Kind::Rows { rows, .. } => rows.partition_point(|r| r.first <= cell).saturating_sub(1),
        }
    }

    /// The row at `y`, the first or the last beyond the list.
    pub fn row_at(&self, y: f32) -> usize {
        let last = self.row_count().saturating_sub(1);
        match &self.kind {
            Kind::Even { h, .. } => ((y / h).max(0.0) as usize).min(last),
            Kind::Rows { rows, .. } => rows
                .partition_point(|r| r.y <= y)
                .saturating_sub(1)
                .min(last),
        }
    }

    /// The pictures of row `row`; empty past the last one.
    pub fn row_items(&self, row: usize) -> Range<usize> {
        let cells = self.row_cells(row);
        self.first_of(cells.start)..self.first_of(cells.end)
    }

    fn row_cells(&self, row: usize) -> Range<usize> {
        match &self.kind {
            Kind::Even { columns, .. } => {
                (row.saturating_mul(columns.n)).min(self.n)
                    ..((row + 1).saturating_mul(columns.n)).min(self.n)
            }
            Kind::Rows { rows, .. } => {
                let first = |r: usize| rows.get(r).map_or(self.n, |r| r.first);
                first(row)..first(row + 1)
            }
        }
    }

    /// A row's top and height.
    fn row_place(&self, row: usize) -> (f32, f32) {
        match &self.kind {
            Kind::Even { h, .. } => (row as f32 * h, *h),
            Kind::Rows { rows, .. } => rows.get(row).map_or((0.0, 0.0), |r| (r.y, r.h)),
        }
    }

    /// Picture `idx`'s cell.
    pub fn place(&self, idx: usize) -> Place {
        let cell = self.cell_of(idx);
        let (y, h) = self.row_place(self.cell_row(cell));
        let (x, w) = match &self.kind {
            Kind::Even { columns, .. } => (columns.x(cell % columns.n), columns.cell),
            Kind::Rows { cells, .. } => cells.get(cell).copied().unwrap_or((0.0, 0.0)),
        };
        Place { x, y, w, h }
    }

    /// The first picture of the cell at a point; None in a wide margin, above the list or past its end.
    pub fn at(&self, x: f32, y: f32) -> Option<usize> {
        if y < 0.0 || y >= self.height() {
            return None;
        }
        let row = self.row_cells(self.row_at(y));
        let cell = match &self.kind {
            Kind::Even { columns, .. } => {
                columns.at(x).map(|c| row.start + c).filter(|i| *i < self.n)
            }
            Kind::Rows { cells, .. } => {
                let reach = SCROLLBAR_W / 2.0;
                let (first, last) = (cells[row.start], cells[row.end - 1]);
                (x >= first.0 - reach && x <= last.0 + last.1 + reach).then(|| self.in_row(row, x))
            }
        };
        cell.map(|c| self.first_of(c))
    }

    /// The picture nearest to a point (the zoom's anchor needs one everywhere).
    pub fn near(&self, x: f32, y: f32) -> usize {
        let row = self.row_cells(self.row_at(y));
        self.first_of(self.in_row(row, x))
    }

    /// The cell of `row` nearest to `x`.
    fn in_row(&self, row: Range<usize>, x: f32) -> usize {
        let i = match &self.kind {
            Kind::Even { columns, .. } => row.start + columns.near(x),
            Kind::Rows { cells, .. } => {
                let right = |c: &(f32, f32)| c.0 + c.1 <= x;
                row.start + cells[row.clone()].partition_point(right)
            }
        };
        i.min(row.end.saturating_sub(1))
    }

    /// The picture one row below `idx`; the list's last one from the last row.
    pub fn down(&self, idx: usize) -> usize {
        self.rows_off(idx, 1)
    }

    /// The picture one row above `idx`; the list's first one from the first row.
    pub fn up(&self, idx: usize) -> usize {
        self.rows_off(idx, -1)
    }

    /// The picture a screen of `view_h` below (`down`) or above `idx`.
    pub fn page(&self, idx: usize, view_h: f32, down: bool) -> usize {
        let rows = match &self.kind {
            Kind::Even { h, .. } => (view_h / h).ceil().max(1.0) as isize,
            Kind::Rows { .. } => {
                let row = self.row_of(idx);
                let y = self.row_place(row).0;
                let to = self.row_at(if down { y + view_h } else { y - view_h });
                (to.abs_diff(row).max(1)) as isize
            }
        };
        self.rows_off(idx, if down { rows } else { -rows })
    }

    /// The picture `by` rows from `idx`: the same column, in filled rows the one nearest to its middle.
    fn rows_off(&self, idx: usize, by: isize) -> usize {
        let last = self.n.saturating_sub(1);
        let cell = self.cell_of(idx);
        let to = self.cell_row(cell) as isize + by;
        if to < 0 {
            return 0;
        }
        if to >= self.row_count() as isize {
            return self.first_of(last);
        }
        self.first_of(match &self.kind {
            Kind::Even { columns, .. } => {
                (cell as isize + by * columns.n as isize).clamp(0, last as isize) as usize
            }
            Kind::Rows { cells, .. } => {
                let middle = |i: usize| cells.get(i).map_or(0.0, |c| c.0 + c.1 / 2.0);
                let here = middle(cell);
                let off = |i: &usize| (middle(*i) - here).abs();
                let row = self.row_cells(to as usize);
                row.min_by(|a, b| off(a).total_cmp(&off(b))).unwrap_or(last)
            }
        })
    }
}

/// Fills rows one after another.
struct Filler {
    width: f32,
    target: f32,
    foot: f32,
    rows: Vec<Row>,
    cells: Vec<(f32, f32)>,
    y: f32,
}

impl Filler {
    /// The height of the pictures of a row that fills the width with `ratios`.
    fn filled(&self, ratios: &[f32]) -> f32 {
        let pad = 2.0 * INSET * ratios.len() as f32;
        ((self.width - pad) / ratios.iter().sum::<f32>()).max(1.0)
    }

    /// How far a row's height is from the one wanted, the same for twice and for half of it.
    fn off(&self, ratios: &[f32]) -> f32 {
        (self.filled(ratios) / self.target).ln().abs()
    }

    /// Rows over the pictures `range`. A `closed` part's last row fills the width too, since another row
    /// follows it; the list's own last row does not.
    fn fill(&mut self, ratios: &[f32], range: Range<usize>, closed: bool) {
        let mut first = range.start;
        let mut last_full = None;
        while first < range.end {
            let mut end = first + 1;
            while end < range.end && self.filled(&ratios[first..end]) > self.target {
                end += 1;
            }
            let full = self.filled(&ratios[first..end]) <= self.target;
            if full
                && end - first > 1
                && self.off(&ratios[first..end - 1]) < self.off(&ratios[first..end])
            {
                end -= 1;
            }
            if full {
                self.row(ratios, first..end, f32::MAX);
                last_full = Some(first);
            } else if !closed {
                self.row(ratios, first..end, 1.0);
            } else if let Some(before) =
                last_full.filter(|_| self.filled(&ratios[first..end]) > self.target * 1.25)
            {
                // too few pictures left for a row of their own: shared out over it and the one before
                self.unrow();
                let cost = |cut: usize| {
                    self.off(&ratios[before..cut])
                        .max(self.off(&ratios[cut..end]))
                };
                let cut = (before + 1..end).min_by(|a, b| cost(*a).total_cmp(&cost(*b)));
                match cut.filter(|c| cost(*c) < self.off(&ratios[before..end])) {
                    Some(cut) => {
                        self.row(ratios, before..cut, f32::MAX);
                        self.row(ratios, cut..end, f32::MAX);
                    }
                    None => self.row(ratios, before..end, f32::MAX),
                }
            } else {
                self.row(ratios, first..end, TALLEST);
            }
            first = end;
        }
    }

    /// One row over `range`, as high as fills the width, at most `most` times the height wanted.
    fn row(&mut self, ratios: &[f32], range: Range<usize>, most: f32) {
        let fills = self.filled(&ratios[range.clone()]);
        let inner = fills.min(self.target * most);
        let mut x = 0.0f32;
        let mut left = 0.0f32;
        for i in range.clone() {
            x += ratios[i] * inner + 2.0 * INSET;
            // edges on whole points: a thumbnail between two would blur
            let right = if i + 1 == range.end && inner == fills {
                self.width
            } else {
                x.round()
            };
            self.cells.push((left, right - left));
            left = right;
        }
        let h = (inner + 2.0 * INSET).round() + self.foot;
        self.rows.push(Row {
            first: range.start,
            y: self.y,
            h,
        });
        self.y += h;
    }

    /// The last row taken back.
    fn unrow(&mut self) {
        if let Some(r) = self.rows.pop() {
            self.cells.truncate(r.first);
            self.y = r.y;
        }
    }

    /// Row `r` of `old`, under what is there so far.
    fn copy(&mut self, old: &Layout, r: usize) {
        let Kind::Rows { rows, cells, .. } = &old.kind else {
            return;
        };
        let row = rows[r];
        self.rows.push(Row { y: self.y, ..row });
        self.cells.extend_from_slice(&cells[old.row_cells(r)]);
        self.y += row.h;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(side: f32, shape: f32) -> Cell {
        let foot = 0.0;
        Cell { side, shape, foot }
    }

    fn even(n: usize, w: f32, side: f32, shape: f32) -> Layout {
        Layout::even(n, w, cell(side, shape))
    }

    fn rows(
        ratios: &[f32],
        w: f32,
        side: f32,
        shape: f32,
        old: Option<(&Layout, Range<usize>)>,
    ) -> Layout {
        Layout::rows(ratios, w, cell(side, shape), old)
    }

    #[test]
    fn a_name_takes_its_height_from_no_picture() {
        let named = Cell {
            foot: 18.0,
            ..cell(160.0, LANDSCAPE)
        };
        let ratios = mixed(100);
        for (plain, with) in [
            (
                even(100, 1283.0, 160.0, LANDSCAPE),
                Layout::even(100, 1283.0, named),
            ),
            (
                rows(&ratios, 1283.0, 160.0, LANDSCAPE, None),
                Layout::rows(&ratios, 1283.0, named, None),
            ),
        ] {
            for i in 0..100 {
                let (a, b) = (plain.place(i), with.place(i));
                assert_eq!((a.x, a.w, a.h + 18.0), (b.x, b.w, b.h), "{i}");
                assert_eq!(b.y, a.y + 18.0 * plain.row_of(i) as f32, "{i}");
            }
        }
        // the names switched on: no row of the layout without them is kept
        let old = rows(&ratios, 1283.0, 160.0, LANDSCAPE, None);
        let new = Layout::rows(&ratios, 1283.0, named, Some((&old, 20..40)));
        assert_eq!(new, Layout::rows(&ratios, 1283.0, named, None));
    }

    const LANDSCAPE: f32 = 0.75;

    /// Width over height of `n` pictures: landscapes, portraits, squares, a panorama now and then.
    fn mixed(n: usize) -> Vec<f32> {
        let kinds = [1.5, 1.333, 0.75, 1.0, 1.778, 0.667, 1.333, 3.2];
        (0..n)
            .map(|i| kinds[(i * 7 + i / 5) % kinds.len()])
            .collect()
    }

    fn middle(p: Place) -> (f32, f32) {
        (p.x + p.w / 2.0, p.y + p.h / 2.0)
    }

    /// Both shapes over many windows.
    fn all(n: usize) -> Vec<Layout> {
        let mut out = Vec::new();
        for w in [200.0, 640.0, 1000.0, 1283.0, 1920.0, 3840.0] {
            for side in [96.0, 160.0, 313.0] {
                for shape in [0.5, LANDSCAPE, 1.0, 1.5, 2.0] {
                    out.push(even(n, w, side, shape));
                    out.push(rows(&mixed(n), w, side, shape, None));
                }
            }
        }
        out
    }

    #[test]
    fn a_folders_shape_is_the_mean_of_its_pictures() {
        assert_eq!(shape_of([]), None);
        assert_eq!(shape_of([(0, 10)]), None);
        let near = |a: Option<f32>, b: f32| (a.unwrap() - b).abs() < 0.001;
        assert!(near(shape_of([(4000, 3000); 5]), 0.75));
        assert!(near(shape_of([(3000, 4000)]), 1.3333));
        // as many of each: a square, whichever comes first
        assert!(near(shape_of([(4000, 3000), (3000, 4000)]), 1.0));
        assert!(near(shape_of([(10_000, 900)]), 0.5), "a panorama is held");
    }

    #[test]
    fn a_landscape_folder_shows_a_third_more_and_a_square_one_stays() {
        assert_eq!(cell_size(160.0, 1.0), (160.0, 160.0));
        assert_eq!(cell_size(160.0, 0.75), (160.0, 123.0));
        assert_eq!(cell_size(160.0, 4.0 / 3.0), (123.0, 160.0));
        let on_screen = |l: &Layout| l.row_items(l.row_at(1080.0)).end;
        let square = even(1000, 1920.0, 160.0, 1.0);
        for shape in [0.75, 4.0 / 3.0] {
            let own = even(1000, 1920.0, 160.0, shape);
            let more = on_screen(&own) as f32 / on_screen(&square) as f32;
            assert!((1.2..=1.4).contains(&more), "{shape}: {more}");
        }
    }

    #[test]
    fn every_cell_is_found_under_its_own_middle_and_none_lies_over_another() {
        for l in all(203) {
            assert_eq!(l.len(), 203);
            let mut before: Option<Place> = None;
            for i in 0..l.len() {
                let p = l.place(i);
                let (x, y) = middle(p);
                assert_eq!(l.at(x, y), Some(i), "{i} {p:?}");
                assert_eq!(l.near(x, y), i);
                assert!(l.row_items(l.row_of(i)).contains(&i));
                assert_eq!(l.row_at(y), l.row_of(i));
                assert_eq!((p.x, p.y), (p.x.round(), p.y.round()), "whole points");
                if let Some(b) = before {
                    let beside = b.y == p.y && b.x + b.w <= p.x;
                    let below = b.y + b.h <= p.y;
                    assert!(beside || below, "{i}: {b:?} {p:?}");
                }
                before = Some(p);
            }
            let last = l.place(202);
            assert_eq!(l.height(), last.y + last.h);
            assert_eq!(l.at(10.0, l.height() + 1.0), None);
            assert_eq!(l.at(10.0, -1.0), None);
        }
    }

    #[test]
    fn a_shared_cell_stands_for_all_its_pictures() {
        // pictures 10 to 21 share a cell, and so do the list's last four
        let firsts = crate::burst::cell_starts(203, [10..22, 199..203]);
        let n = firsts.len() - 1;
        assert_eq!(n, 203 - 11 - 3);
        for plain in all(n) {
            let l = plain.clone().shared(firsts.clone());
            assert_eq!((l.len(), l.height()), (n, plain.height()));
            let same = |i: usize, cell: usize| assert_eq!(l.place(i), plain.place(cell), "{i}");
            same(9, 9);
            (10..22).for_each(|i| same(i, 10));
            same(22, 11);
            (199..203).for_each(|i| same(i, n - 1));
            for i in 0..203 {
                let first = l.members(i).start;
                let (x, y) = middle(l.place(i));
                assert_eq!((l.at(x, y), l.near(x, y)), (Some(first), first), "{i}");
                assert!(l.row_items(l.row_of(i)).contains(&i), "{i}");
                assert_eq!(
                    l.row_of(l.down(i)),
                    (l.row_of(i) + 1).min(l.row_count() - 1)
                );
                assert_eq!(l.up(l.members(i).end - 1), l.up(first));
            }
            assert_eq!((l.members(15), l.members(202)), (10..22, 199..203));
            assert_eq!(
                (l.beside(9, 1), l.beside(15, 1), l.beside(22, -1)),
                (10, 22, 10)
            );
            assert_eq!(
                (l.beside(0, -1), l.beside(202, 1), l.beside(202, 0)),
                (0, 199, 199)
            );
            let some: Vec<usize> = l.cells(8..24).collect();
            assert_eq!(some, [8, 9, 10, 22, 23]);
            assert_eq!(l.cells(5..5).count(), 0);
            let rows: Vec<usize> = (0..l.row_count())
                .flat_map(|r| l.cells(l.row_items(r)))
                .collect();
            assert_eq!(rows, firsts[..n]);
        }
        // rows kept on screen are told by pictures too
        let unread = rows(&vec![1.0 / LANDSCAPE; n], 1283.0, 160.0, LANDSCAPE, None).shared(firsts);
        let new = rows(&mixed(n), 1283.0, 160.0, LANDSCAPE, Some((&unread, 60..80)));
        assert!(new.held());
        for i in 60..80 {
            assert_eq!(unread.place(i).x, new.place(i - 11).x, "{i}");
        }
    }

    #[test]
    fn an_empty_list_and_one_picture() {
        for l in all(0) {
            assert_eq!((l.height(), l.row_count(), l.at(5.0, 5.0)), (0.0, 0, None));
            assert_eq!((l.up(0), l.down(0), l.page(0, 500.0, true)), (0, 0, 0));
        }
        for l in all(1) {
            assert_eq!((l.row_count(), l.up(0), l.down(0)), (1, 0, 0));
        }
    }

    #[test]
    fn the_arrows_go_a_row_and_stop_at_the_ends() {
        for l in all(203) {
            for i in 0..203 {
                let (u, d) = (l.up(i), l.down(i));
                let row = l.row_of(i);
                if row == 0 {
                    assert_eq!(u, 0);
                } else {
                    assert_eq!(l.row_of(u), row - 1);
                }
                if row + 1 == l.row_count() {
                    assert_eq!(d, 202);
                } else {
                    assert_eq!(l.row_of(d), row + 1, "{i}");
                }
                assert!(l.page(i, 900.0, true) >= d.min(202) || l.row_of(d) == l.row_count() - 1);
                assert!(l.page(i, 900.0, false) <= u);
            }
        }
        // an even grid comes back to where it was
        let l = even(203, 1000.0, 160.0, LANDSCAPE);
        let i = 50;
        assert_eq!((l.up(l.down(i)), l.down(l.up(i))), (i, i));
    }

    #[test]
    fn down_in_filled_rows_goes_to_the_nearest_below() {
        let l = rows(&mixed(203), 1283.0, 160.0, LANDSCAPE, None);
        for i in 0..203 {
            let d = l.down(i);
            if l.row_of(d) == l.row_of(i) {
                continue;
            }
            let here = middle(l.place(i)).0;
            let off = |j: usize| (middle(l.place(j)).0 - here).abs();
            assert!(l.row_items(l.row_of(d)).all(|j| off(j) >= off(d)));
        }
    }

    #[test]
    fn a_filled_row_reaches_the_edge_and_cuts_nothing() {
        for w in [640.0, 1283.0, 1920.0] {
            let ratios = mixed(203);
            let l = rows(&ratios, w, 160.0, LANDSCAPE, None);
            let target = cell_size(160.0, LANDSCAPE).1;
            for r in 0..l.row_count() {
                let items = l.row_items(r);
                let end = l.place(items.end - 1);
                if r + 1 < l.row_count() {
                    assert_eq!(end.x + end.w, w - SCROLLBAR_W, "row {r}");
                    assert!(
                        (0.5..=1.7).contains(&(end.h / target)),
                        "row {r}: {}",
                        end.h
                    );
                } else {
                    assert!(end.h <= target && end.x + end.w <= w - SCROLLBAR_W);
                }
                for i in items {
                    let p = l.place(i);
                    let got = (p.w - 2.0 * INSET) / (p.h - 2.0 * INSET);
                    assert!(
                        (got / ratios[i].min(RATIO.1) - 1.0).abs() < 0.05,
                        "{i}: {got} for {}",
                        ratios[i]
                    );
                }
            }
        }
    }

    #[test]
    fn what_is_on_screen_stays_while_sizes_are_read() {
        let known = mixed(400);
        let (w, side) = (1283.0, 160.0);
        // nothing read yet: every picture counts as the folder's shape
        let mut now = vec![1.0 / LANDSCAPE; 400];
        let mut l = rows(&now, w, side, LANDSCAPE, None);
        for screen in [200usize..230, 0..20, 370..400] {
            let on = l.row_of(screen.start)..l.row_of(screen.end - 1) + 1;
            let keep = l.row_items(on.start).start..l.row_items(on.end - 1).end;
            for upto in [57, 211, 333, 400] {
                now[..upto].copy_from_slice(&known[..upto]);
                let new = rows(&now, w, side, LANDSCAPE, Some((&l, keep.clone())));
                let up = l.place(keep.start).y - new.place(keep.start).y;
                for i in keep.clone() {
                    let (a, b) = (l.place(i), new.place(i));
                    assert_eq!(
                        (a.x, a.y - up, a.w, a.h),
                        (b.x, b.y, b.w, b.h),
                        "{i} after {upto}"
                    );
                }
                for r in 0..new.row_of(keep.start) {
                    let end = new.place(new.row_items(r).end - 1);
                    let full = end.x + end.w == w - SCROLLBAR_W;
                    assert!(full || keep.start < 6, "row {r} above the screen is full");
                }
                l = new;
            }
        }
    }

    #[test]
    fn rows_kept_unread_get_their_shapes_once_they_are_off_screen() {
        let known = mixed(300);
        let lay = |r: &[f32], old| rows(r, 1283.0, 160.0, LANDSCAPE, old);
        let unread = lay(&[1.0 / LANDSCAPE; 300], None);
        assert!(!unread.held());
        let kept = lay(&known, Some((&unread, 100..130)));
        assert!(kept.held());
        // still there: still kept
        assert!(lay(&known, Some((&kept, 100..130))).held());
        // scrolled away: every row has its pictures' own shapes
        let after = lay(&known, Some((&kept, 200..230)));
        assert!(!after.held());
        for (i, ratio) in known.iter().enumerate().take(130).skip(100) {
            let p = after.place(i);
            let got = (p.w - 2.0 * INSET) / (p.h - 2.0 * INSET);
            assert!((got / ratio.min(RATIO.1) - 1.0).abs() < 0.05, "{i}: {got}");
        }
    }

    #[test]
    fn a_picture_taken_out_moves_nothing_before_it() {
        let ratios = mixed(300);
        let l = rows(&ratios, 1283.0, 160.0, LANDSCAPE, None);
        let mut less = ratios.clone();
        less.remove(150);
        let new = rows(&less, 1283.0, 160.0, LANDSCAPE, Some((&l, 100..180)));
        for i in 0..l.row_items(l.row_of(150)).start {
            assert_eq!(l.place(i), new.place(i));
        }
        assert_eq!(new.len(), 299);
        // another width starts over
        let wide = rows(&less, 1920.0, 160.0, LANDSCAPE, Some((&new, 0..10)));
        assert_eq!(wide, rows(&less, 1920.0, 160.0, LANDSCAPE, None));
    }

    /// Each column's left edge and the margins at the two sides.
    fn laid(avail: f32, cell: f32) -> (Columns, Vec<f32>, f32, f32) {
        let c = Columns::new(avail, cell);
        let xs: Vec<f32> = (0..c.n).map(|i| c.x(i)).collect();
        let right = avail - (xs[c.n - 1] + cell);
        (c, xs.clone(), xs[0], right)
    }

    #[test]
    fn the_leftover_width_goes_into_the_gaps() {
        for avail in [1280.0_f32, 1366.0, 1919.0, 1920.0, 3440.0, 700.0, 333.0] {
            for cell in [96.0_f32, 160.0, 200.0, 313.0, 512.0] {
                if avail < cell {
                    continue;
                }
                let (c, xs, left, right) = laid(avail, cell);
                let at = format!("{avail} / {cell}: {xs:?}");
                // the count is what it was: whole cells beside the scroll bar's reserve
                let was = (((avail - SCROLLBAR_W) / cell).floor() as usize).max(1);
                assert_eq!(c.n, was, "{at}");
                assert!((left - right).abs() <= 1.0, "{left} {right} at {at}");
                // no cell under another, no gap over a quarter of one, every gap within a point
                for w in xs.windows(2) {
                    let gap = w[1] - w[0] - cell;
                    assert!((0.0..=cell / 4.0 + 1.0).contains(&gap), "{gap} at {at}");
                    assert!((w[1] - w[0] - c.pitch).abs() <= 1.0, "{at}");
                }
                if c.n > 4 {
                    assert!((left - SCROLLBAR_W / 2.0).abs() <= 1.0, "flush: {at}");
                }
            }
        }
    }

    #[test]
    fn a_pointer_finds_its_column_and_the_gaps_belong_to_their_neighbours() {
        let (c, xs, ..) = laid(1280.0, 160.0);
        assert_eq!(c.n, 7);
        for (i, x) in xs.iter().enumerate() {
            for inside in [0.0, 80.0, 159.0] {
                assert_eq!(c.at(x + inside), Some(i), "{x} + {inside}");
            }
        }
        // the first gap, 24 points wide: its left half is column 0's, its right half column 1's
        let gap = c.pitch - 160.0;
        assert!(gap > 20.0, "{gap}");
        assert_eq!(c.at(xs[0] + 160.0 + gap * 0.4), Some(0));
        assert_eq!(c.at(xs[0] + 160.0 + gap * 0.6), Some(1));
        // the window's edges are the outer columns'
        assert_eq!(c.at(0.0), Some(0));
        assert_eq!(c.at(1279.0), Some(6));
        // two large columns keep wide margins, and a click far out is no cell
        let wide = Columns::new(1500.0, 512.0);
        assert_eq!(wide.n, 2);
        assert_eq!(wide.at(1.0), None);
        assert_eq!(wide.at(1499.0), None);
        assert_eq!(wide.at(wide.x(1) + 1.0), Some(1));
    }
}
