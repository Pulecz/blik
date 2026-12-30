//! The ways a folder is seen beside a single picture ([`FolderView`], T-612, D-509) and what the third of them, the
//! details list (T-613, D-510), shows: its columns, their places, their words and the order each one's heading asks
//! for. Plain data; `crates/blik/src/details.rs` draws it.

use std::cmp::Ordering;

use crate::cell_name::Facts;
use crate::input::OrderPick;

/// How the pictures of a folder stand beside each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FolderView {
    /// Equal cells in the folder's shape.
    #[default]
    Grid,
    /// Rows filled to the edge, each picture in its own shape.
    Rows,
    /// One line a file.
    Details,
}

impl FolderView {
    pub const ALL: [FolderView; 3] = [FolderView::Grid, FolderView::Rows, FolderView::Details];

    /// Its word in `[grid] shape` and in `session.toml`.
    pub fn name(self) -> &'static str {
        match self {
            FolderView::Grid => "folder",
            FolderView::Rows => "rows",
            FolderView::Details => "details",
        }
    }

    pub fn from_name(s: &str) -> Option<FolderView> {
        FolderView::ALL.into_iter().find(|v| v.name() == s)
    }
}

/// The heights a line can have in points, and the one the list starts with.
pub const LINES: [f32; 5] = [28.0, 40.0, 56.0, 76.0, 100.0];
pub const LINE_START: usize = 2;

/// The free points at both sides of a column's words.
pub const PAD: f32 = 8.0;
/// The name keeps at least this much: a narrower window loses columns instead.
const LEAST_NAME: f32 = 160.0;

/// What a line tells of its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Name,
    Type,
    Pixels,
    Size,
    Date,
    Rating,
}

impl Column {
    /// Left to right.
    pub const ALL: [Column; 6] = [
        Column::Name,
        Column::Type,
        Column::Pixels,
        Column::Size,
        Column::Date,
        Column::Rating,
    ];

    pub fn heading(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Type => "Type",
            Column::Pixels => "Dimensions",
            Column::Size => "Size",
            Column::Date => "Date",
            Column::Rating => "Rating",
        }
    }

    /// The order a click on the heading asks for.
    pub fn order(self) -> OrderPick {
        match self {
            Column::Name => OrderPick::Name,
            Column::Type => OrderPick::Type,
            Column::Pixels => OrderPick::Pixels,
            Column::Size => OrderPick::Size,
            Column::Date => OrderPick::Time,
            Column::Rating => OrderPick::Rating,
        }
    }

    /// Numbers stand at the right edge of their column, so their digits are under each other.
    pub fn at_the_right(self) -> bool {
        matches!(self, Column::Pixels | Column::Size)
    }

    /// Its width; the name takes what is left.
    fn width(self) -> f32 {
        match self {
            Column::Name => 0.0,
            Column::Type => 72.0,
            Column::Pixels => 116.0,
            Column::Size => 92.0,
            Column::Date => 144.0,
            Column::Rating => 104.0,
        }
    }

    /// The words of a line in this column; "" where nobody knows (yet). `stars` is the rating of the XMP file.
    pub fn words(self, name: &str, f: &Facts, stars: Option<i32>) -> String {
        match self {
            Column::Name => name.to_string(),
            Column::Type => type_of(name).to_uppercase(),
            Column::Pixels => f
                .dims
                .map(|(w, h)| format!("{w} x {h}"))
                .unwrap_or_default(),
            Column::Size => f.bytes.map(crate::units::bytes).unwrap_or_default(),
            Column::Date => f
                .taken
                .map(|d| {
                    format!(
                        "{:04}-{:02}-{:02} {:02}:{:02}",
                        d.year, d.month, d.day, d.hour, d.minute
                    )
                })
                .unwrap_or_default(),
            Column::Rating => stars.map(|n| n.to_string()).unwrap_or_default(),
        }
    }
}

/// A column's place on a line: its left edge and its width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub column: Column,
    pub x: f32,
    pub w: f32,
}

/// The width of the small picture in front of a line `line` points high.
pub fn picture_width(line: f32) -> f32 {
    (line * 1.5 + 6.0).round()
}

/// The columns of a list `avail_w` points wide with lines `line` points high. The headings and every line ask this one
/// function, so a heading stands over its column. Where the name would get too narrow, columns go: the type first,
/// which the name ends with, the size last.
pub fn places(avail_w: f32, line: f32) -> Vec<Place> {
    let start = picture_width(line);
    let end = avail_w - crate::grid_layout::SCROLLBAR_W;
    let mut shown = Column::ALL.to_vec();
    let name_w = |shown: &[Column]| end - start - shown.iter().map(|c| c.width()).sum::<f32>();
    for goes in [
        Column::Type,
        Column::Rating,
        Column::Pixels,
        Column::Date,
        Column::Size,
    ] {
        if name_w(&shown) >= LEAST_NAME {
            break;
        }
        shown.retain(|c| *c != goes);
    }
    let name = name_w(&shown).max(1.0);
    let mut x = start;
    shown
        .into_iter()
        .map(|column| {
            let w = if column == Column::Name {
                name
            } else {
                column.width()
            };
            let place = Place { column, x, w };
            x += w;
            place
        })
        .collect()
}

/// A file's type, its name's extension; "" without one.
pub fn type_of(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => ext,
        _ => "",
    }
}

/// The places of `keys` sorted by `cmp`; what has no key follows at the end, equals keep their order.
pub fn sorted<K>(keys: &[Option<K>], cmp: impl Fn(&K, &K) -> Ordering) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..keys.len()).collect();
    idx.sort_by(|&a, &b| match (&keys[a], &keys[b]) {
        (Some(x), Some(y)) => cmp(x, y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    });
    idx
}

/// `order` turned round. What is not `known` stays behind the rest either way: nobody looks for it first.
pub fn turned_round(order: Vec<usize>, known: impl Fn(usize) -> bool) -> Vec<usize> {
    let (mut front, back): (Vec<usize>, Vec<usize>) = order.into_iter().partition(|i| known(*i));
    front.reverse();
    front.extend(back);
    front
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_view_has_one_word_in_the_config_and_the_state_file() {
        for v in FolderView::ALL {
            assert_eq!(FolderView::from_name(v.name()), Some(v));
        }
        assert_eq!(FolderView::from_name("grid"), None);
        assert_eq!(FolderView::default(), FolderView::Grid);
    }

    #[test]
    fn the_columns_fill_the_line_and_a_narrow_one_keeps_the_name() {
        for line in LINES {
            for w in [1280.0, 900.0, 640.0, 420.0, 330.0, 100.0] {
                let at = places(w, line);
                assert_eq!(at[0].column, Column::Name);
                assert_eq!(at[0].x, picture_width(line));
                for (a, b) in at.iter().zip(&at[1..]) {
                    assert_eq!(a.x + a.w, b.x, "{w} {line}: no gap, none over another");
                }
                let end = at.last().map(|p| p.x + p.w).unwrap_or_default();
                assert!(w < 200.0 || (end - (w - 16.0)).abs() < 0.01, "{w} {line}");
                assert!(at.len() == 1 || at[0].w >= LEAST_NAME, "{w} {line}: {at:?}");
            }
        }
        assert_eq!(places(1280.0, 56.0).len(), 6);
        let left: Vec<Column> = places(420.0, 28.0).iter().map(|p| p.column).collect();
        assert_eq!(left, [Column::Name, Column::Size], "the size goes last");
    }

    #[test]
    fn a_line_says_what_is_known_and_leaves_the_rest_empty() {
        let f = Facts {
            bytes: Some(2_500_000),
            dims: Some((6000, 4000)),
            taken: Some(crate::organize::CaptureDate {
                year: 2026,
                month: 6,
                day: 1,
                hour: 7,
                minute: 5,
                second: 9,
            }),
        };
        let line = |f: &Facts, stars| Column::ALL.map(|c| c.words("a.b.Jpeg", f, stars));
        assert_eq!(
            line(&f, Some(4)),
            [
                "a.b.Jpeg",
                "JPEG",
                "6000 x 4000",
                &crate::units::bytes(2_500_000),
                "2026-06-01 07:05",
                "4"
            ]
        );
        assert_eq!(
            line(&Facts::default(), None),
            ["a.b.Jpeg", "JPEG", "", "", "", ""]
        );
        assert_eq!(type_of(".hidden"), "");
        assert_eq!(type_of("plain"), "");
    }

    #[test]
    fn what_nobody_knows_stands_last_both_ways() {
        let keys = [Some(3), None, Some(1), Some(3), None, Some(2)];
        let up = sorted(&keys, |a, b| a.cmp(b));
        assert_eq!(up, [2, 5, 0, 3, 1, 4], "equals keep their order");
        let down = turned_round(up, |i| keys[i].is_some());
        assert_eq!(down, [3, 0, 5, 2, 1, 4]);
    }
}
