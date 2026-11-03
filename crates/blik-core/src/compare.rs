//! Compare view geometry (T-051, D-136, DESIGN 17): the split of the draw area into an active and a
//! reference pane, and the reference's view derived from the active one while the panes are linked.
//! Toolkit-agnostic: rectangles are `Pane`s in points, views are [`ViewState`]s.

use crate::playlist::ItemId;
use crate::view::{base_scale, fit_scale, ScaleMode, ViewState};

/// Points between the two panes.
pub const GAP: f32 = 4.0;

/// How the two panes share the area: active left / reference right, or active top / reference bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Split {
    SideBySide,
    Stacked,
}

impl Split {
    /// The other split (the `v` key).
    pub fn flipped(self) -> Split {
        match self {
            Split::SideBySide => Split::Stacked,
            Split::Stacked => Split::SideBySide,
        }
    }
}

/// What "linked" lines up: the same region of each picture (zoom relative to each pane's fit) or the same
/// pixel scale (one picture pixel covers the same screen pixels in both panes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    Region,
    Pixel,
}

impl LinkMode {
    /// The other mode (the `z` key).
    pub fn toggled(self) -> LinkMode {
        match self {
            LinkMode::Region => LinkMode::Pixel,
            LinkMode::Pixel => LinkMode::Region,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            LinkMode::Region => "same region",
            LinkMode::Pixel => "same pixel",
        }
    }
}

/// An axis-aligned rectangle in points: top-left corner and size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pane {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Pane {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Pane {
        Pane {
            x,
            y,
            w: w.max(0.0),
            h: h.max(0.0),
        }
    }

    pub fn size(&self) -> (f32, f32) {
        (self.w, self.h)
    }
}

/// One pane: the picture's rectangle and the one-line strip under it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cell {
    pub picture: Pane,
    pub strip: Pane,
}

/// The two cells of `split` inside `area`, active first. Each cell is half the area minus half the gap;
/// its strip (`strip_h` points) sits at the bottom of the cell.
pub fn cells(area: Pane, split: Split, strip_h: f32) -> [Cell; 2] {
    let cell = |x: f32, y: f32, w: f32, h: f32| {
        let s = strip_h.min(h);
        Cell {
            picture: Pane::new(x, y, w, h - s),
            strip: Pane::new(x, y + h - s, w, s),
        }
    };
    match split {
        Split::SideBySide => {
            let w = ((area.w - GAP) / 2.0).max(0.0);
            [
                cell(area.x, area.y, w, area.h),
                cell(area.x + w + GAP, area.y, w, area.h),
            ]
        }
        Split::Stacked => {
            let h = ((area.h - GAP) / 2.0).max(0.0);
            [
                cell(area.x, area.y, area.w, h),
                cell(area.x, area.y + h + GAP, area.w, h),
            ]
        }
    }
}

/// The area two pictures cover when each is fit into its pane of `split`.
fn shown_area(area: Pane, split: Split, strip_h: f32, a: (u32, u32), b: (u32, u32)) -> f32 {
    let [ca, cb] = cells(area, split, strip_h);
    let fit_area = |(w, h): (u32, u32), p: Pane| {
        let s = fit_scale(w, h, p.w, p.h);
        w as f32 * s * h as f32 * s
    };
    fit_area(a, ca.picture) + fit_area(b, cb.picture)
}

/// The split that shows the two pictures larger at fit (side by side wins a tie).
pub fn auto_split(area: Pane, strip_h: f32, act_dims: (u32, u32), ref_dims: (u32, u32)) -> Split {
    let side = shown_area(area, Split::SideBySide, strip_h, act_dims, ref_dims);
    let stacked = shown_area(area, Split::Stacked, strip_h, act_dims, ref_dims);
    if stacked > side {
        Split::Stacked
    } else {
        Split::SideBySide
    }
}

/// Picture dims as shown under the view's rotation (90 / 270 degrees swap them).
fn turned(view: &ViewState, (w, h): (u32, u32)) -> (u32, u32) {
    if view.rotation_swaps_axes() {
        (h, w)
    } else {
        (w, h)
    }
}

/// The reference's view while linked. `act` shows a `act_dims` picture in a pane of `act_pane` (w, h); the
/// result shows a `ref_dims` picture in `ref_pane` with the same rotation, the same picture fraction at the
/// pane's centre, and either the same zoom relative to each pane's fit (`Region`) or the same screen size of
/// one picture pixel (`Pixel`). The result is expressed in `ScaleMode::Fit` with a zoom multiplier.
pub fn linked_view(
    act: &ViewState,
    act_dims: (u32, u32),
    act_pane: (f32, f32),
    ref_dims: (u32, u32),
    ref_pane: (f32, f32),
    mode: LinkMode,
) -> ViewState {
    let (aw, ah) = turned(act, act_dims);
    let (rw, rh) = turned(act, ref_dims);
    let mut out = ViewState {
        rotation_quarters: act.rotation_quarters,
        ..ViewState::default()
    };
    if aw == 0 || ah == 0 || rw == 0 || rh == 0 {
        return out;
    }
    let act_scale = base_scale(act.mode, aw, ah, act_pane.0, act_pane.1) * act.zoom;
    let act_fit = fit_scale(aw, ah, act_pane.0, act_pane.1);
    let ref_fit = fit_scale(rw, rh, ref_pane.0, ref_pane.1);
    let ref_scale = match mode {
        LinkMode::Region => act_scale / act_fit * ref_fit,
        LinkMode::Pixel => act_scale,
    };
    out.mode = ScaleMode::Fit;
    out.zoom = ref_scale / ref_fit;
    // The pane centre shows the picture point at -pan / scale from the picture's centre; keep its fraction.
    out.pan = (
        act.pan.0 * (rw as f32 * ref_scale) / (aw as f32 * act_scale),
        act.pan.1 * (rh as f32 * ref_scale) / (ah as f32 * act_scale),
    );
    out
}

/// The compare view's own state: the reference picture, its view, and the link and split settings.
#[derive(Debug, Clone)]
pub struct Compare {
    pub reference: ItemId,
    pub view: ViewState,
    pub link: LinkMode,
    pub linked: bool,
    /// `None` = automatic ([`auto_split`]); `v` sets it until compare closes.
    pub split: Option<Split>,
    /// Pairs (T-159, `--compare-pairs`, `loadlist ... compare-pairs`): the list is pictures 1-2,
    /// 3-4, ...; a navigation moves both panes to a whole pair ([`pair_target`]).
    pub pairs: bool,
}

impl Compare {
    pub fn new(reference: ItemId) -> Compare {
        Compare {
            reference,
            view: ViewState::default(),
            link: LinkMode::Region,
            linked: true,
            split: None,
            pairs: false,
        }
    }

    /// Bring the reference's view in line with the active one; unlinked, the reference keeps its view.
    pub fn follow(
        &mut self,
        act: &ViewState,
        act_dims: (u32, u32),
        act_pane: (f32, f32),
        ref_dims: (u32, u32),
        ref_pane: (f32, f32),
    ) {
        if self.linked {
            self.view = linked_view(act, act_dims, act_pane, ref_dims, ref_pane, self.link);
        }
    }
}

/// Pairs mode: the (active, reference) indices a navigation lands on. `cur` is the active pane's
/// index, `asked` the index the key asked for (next = `cur + 1`, prev = `cur - 1`, first = 0, last =
/// `len - 1`, a jump = any), `len` the list's length (even, at least 2). A step of one moves one pair
/// in its direction, any other index goes to the pair holding it; the side the active pane is on
/// (second of the pair as opened, first after `x`) is kept. The ends hold: next on the last pair
/// stays on it.
pub fn pair_target(cur: usize, asked: usize, len: usize) -> (usize, usize) {
    let last_pair = (len / 2).saturating_sub(1);
    let pair = cur / 2;
    let target = if asked == cur + 1 {
        pair + 1
    } else if asked + 1 == cur {
        pair.saturating_sub(1)
    } else {
        asked / 2
    }
    .min(last_pair);
    let second = cur % 2; // 1: the active pane shows the pair's second picture
    (target * 2 + second, target * 2 + 1 - second)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() <= 1e-3 * a.abs().max(b.abs()).max(1.0)
    }

    #[test]
    fn auto_split_side_by_side_for_photos_on_a_wide_screen_and_stacked_for_panoramas() {
        let wide = Pane::new(0.0, 0.0, 3440.0, 1416.0);
        assert_eq!(
            auto_split(wide, 22.0, (6000, 4000), (6000, 4000)),
            Split::SideBySide
        );
        let square = Pane::new(0.0, 0.0, 1416.0, 1416.0);
        assert_eq!(
            auto_split(square, 22.0, (4000, 1000), (4000, 1000)),
            Split::Stacked
        );
    }

    #[test]
    fn both_cells_lie_inside_the_area_and_never_overlap() {
        let area = Pane::new(10.0, 20.0, 3440.0, 1416.0);
        let inside = |p: Pane| {
            p.x >= area.x
                && p.y >= area.y
                && p.x + p.w <= area.x + area.w + 1e-3
                && p.y + p.h <= area.y + area.h + 1e-3
        };
        let overlap = |a: Pane, b: Pane| {
            a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
        };
        for split in [Split::SideBySide, Split::Stacked] {
            let [a, b] = cells(area, split, 22.0);
            for p in [a.picture, a.strip, b.picture, b.strip] {
                assert!(inside(p), "{split:?} {p:?}");
            }
            assert!(!overlap(a.picture, b.picture), "{split:?}");
            assert!(!overlap(a.strip, b.picture) && !overlap(b.strip, a.picture));
            assert!(close(a.strip.h, 22.0) && close(a.strip.y, a.picture.y + a.picture.h));
        }
        assert_eq!(Split::SideBySide.flipped(), Split::Stacked);
    }

    #[test]
    fn same_region_keeps_the_fit_relative_zoom_and_the_centre_fraction() {
        let act = ViewState {
            zoom: 3.0,
            pan: (120.0, -80.0),
            ..ViewState::default()
        };
        let pane = (1700.0, 1394.0);
        let v = linked_view(
            &act,
            (6000, 4000),
            pane,
            (1500, 1000),
            pane,
            LinkMode::Region,
        );
        let act_fit = fit_scale(6000, 4000, pane.0, pane.1);
        let ref_fit = fit_scale(1500, 1000, pane.0, pane.1);
        let (act_scale, ref_scale) = (act_fit * 3.0, ref_fit * v.zoom);
        assert!(close(ref_scale / ref_fit, act_scale / act_fit));
        // the picture fraction at the pane's centre
        let frac = |pan: f32, scale: f32, dim: u32| -pan / scale / dim as f32;
        assert!(close(
            frac(v.pan.0, ref_scale, 1500),
            frac(120.0, act_scale, 6000)
        ));
        assert!(close(
            frac(v.pan.1, ref_scale, 1000),
            frac(-80.0, act_scale, 4000)
        ));
        // same aspect, same pane: same region means the same screen geometry
        assert!(close(v.pan.0, 120.0) && close(v.pan.1, -80.0));
    }

    #[test]
    fn same_pixel_gives_equal_screen_pixels_per_picture_pixel() {
        let act = ViewState {
            mode: ScaleMode::Actual,
            zoom: 2.0,
            pan: (40.0, 10.0),
            rotation_quarters: 1,
        };
        let pane = (1700.0, 1394.0);
        let v = linked_view(
            &act,
            (6000, 4000),
            pane,
            (1500, 1000),
            pane,
            LinkMode::Pixel,
        );
        // rotated a quarter: the fit sees 1000x1500
        let ref_scale = fit_scale(1000, 1500, pane.0, pane.1) * v.zoom;
        assert!(close(ref_scale, 2.0));
        assert_eq!(v.rotation_quarters, 1);
        // a quarter of the size, the same fraction: a quarter of the pan
        assert!(close(v.pan.0, 10.0) && close(v.pan.1, 2.5));
    }

    #[test]
    fn unlinked_the_reference_keeps_its_view_and_relinked_it_follows() {
        let mut c = Compare::new(7);
        c.view.zoom = 4.0;
        c.linked = false;
        let act = ViewState {
            zoom: 2.0,
            ..ViewState::default()
        };
        let pane = (800.0, 600.0);
        c.follow(&act, (800, 600), pane, (800, 600), pane);
        assert!(close(c.view.zoom, 4.0));
        c.linked = true;
        c.follow(&act, (800, 600), pane, (800, 600), pane);
        assert!(close(c.view.zoom, 2.0));
        assert_eq!(c.link.toggled(), LinkMode::Pixel);
    }

    #[test]
    fn a_degenerate_picture_gets_the_default_view() {
        let act = ViewState::default();
        let v = linked_view(
            &act,
            (0, 0),
            (10.0, 10.0),
            (5, 5),
            (10.0, 10.0),
            LinkMode::Region,
        );
        assert!(close(v.zoom, 1.0) && v.pan == (0.0, 0.0));
    }

    #[test]
    fn pairs_step_both_panes_one_pair_and_keep_the_active_side() {
        // 3 pairs: (0,1) (2,3) (4,5); opened: active 1, reference 0
        assert_eq!(pair_target(1, 2, 6), (3, 2), "next");
        assert_eq!(pair_target(3, 2, 6), (1, 0), "prev");
        assert_eq!(pair_target(1, 0, 6), (1, 0), "prev on the first pair stays");
        assert_eq!(pair_target(5, 5, 6), (5, 4), "next on the last pair stays");
        assert_eq!(pair_target(1, 5, 6), (5, 4), "last");
        assert_eq!(pair_target(5, 0, 6), (1, 0), "first");
        assert_eq!(
            pair_target(1, 4, 6),
            (5, 4),
            "a jump lands on the pair holding it"
        );
        // after x the active pane shows the pair's first picture
        assert_eq!(pair_target(0, 1, 6), (2, 3), "next, swapped");
        assert_eq!(pair_target(2, 1, 6), (0, 1), "prev, swapped");
        assert_eq!(
            pair_target(4, 5, 6),
            (4, 5),
            "next on the last pair, swapped"
        );
        // one pair: nothing moves
        assert_eq!(pair_target(1, 1, 2), (1, 0));
    }
}
