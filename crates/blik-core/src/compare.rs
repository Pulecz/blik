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

/// The most panes compare shows (T-331, D-350): the active one, the reference and two pinned.
pub const MAX_PANES: usize = 4;

/// The cells of `n` panes (2 to 4) inside `area`, in screen-slot order: two as [`cells`], three in a
/// row (`SideBySide`) or a column (`Stacked`), four as 2x2 whatever the split (slots 0 1 on top, 2 3
/// below). Each cell's strip sits at its bottom.
pub fn layout(area: Pane, split: Split, strip_h: f32, n: usize) -> Vec<Cell> {
    let cell = |x: f32, y: f32, w: f32, h: f32| {
        let s = strip_h.min(h);
        Cell {
            picture: Pane::new(x, y, w, h - s),
            strip: Pane::new(x, y + h - s, w, s),
        }
    };
    let n = n.clamp(2, MAX_PANES);
    if n == 4 {
        let w = ((area.w - GAP) / 2.0).max(0.0);
        let h = ((area.h - GAP) / 2.0).max(0.0);
        return (0..4)
            .map(|k| {
                let (col, row) = ((k % 2) as f32, (k / 2) as f32);
                cell(area.x + col * (w + GAP), area.y + row * (h + GAP), w, h)
            })
            .collect();
    }
    let gaps = GAP * (n - 1) as f32;
    match split {
        Split::SideBySide => {
            let w = ((area.w - gaps) / n as f32).max(0.0);
            (0..n)
                .map(|k| cell(area.x + k as f32 * (w + GAP), area.y, w, area.h))
                .collect()
        }
        Split::Stacked => {
            let h = ((area.h - gaps) / n as f32).max(0.0);
            (0..n)
                .map(|k| cell(area.x, area.y + k as f32 * (h + GAP), area.w, h))
                .collect()
        }
    }
}

/// The area the pictures cover when each is fit into its cell of `split` (`dims` in slot order).
fn shown_area(area: Pane, split: Split, strip_h: f32, dims: &[(u32, u32)]) -> f32 {
    layout(area, split, strip_h, dims.len())
        .iter()
        .zip(dims)
        .map(|(c, &(w, h))| {
            let s = fit_scale(w, h, c.picture.w, c.picture.h);
            w as f32 * s * h as f32 * s
        })
        .sum()
}

/// The split that shows the two pictures larger at fit (side by side wins a tie).
pub fn auto_split(area: Pane, strip_h: f32, act_dims: (u32, u32), ref_dims: (u32, u32)) -> Split {
    auto_split_of(area, strip_h, &[act_dims, ref_dims])
}

/// [`auto_split`] for 2 or 3 panes (`dims` in slot order); four panes are 2x2 either way.
pub fn auto_split_of(area: Pane, strip_h: f32, dims: &[(u32, u32)]) -> Split {
    let side = shown_area(area, Split::SideBySide, strip_h, dims);
    let stacked = shown_area(area, Split::Stacked, strip_h, dims);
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

/// A pane `a` added (T-331): a picture held there, with its own view (linked as the reference's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pin {
    pub id: ItemId,
    pub view: ViewState,
}

/// The compare view's own state: the reference picture, its view, and the link and split settings.
#[derive(Debug, Clone)]
pub struct Compare {
    pub reference: ItemId,
    pub view: ViewState,
    /// Panes 3 and 4 (T-331, D-350), in the order they were added.
    pub pins: Vec<Pin>,
    /// The screen slot of each role: `slots[0]` the active pane's, `slots[1]` the reference's,
    /// `slots[2 + i]` pin i's; slot k is cell k of [`layout`]. ctrl+tab moves the active role
    /// to the next slot and the pictures stay where they are.
    pub slots: Vec<usize>,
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
            pins: Vec::new(),
            slots: vec![0, 1],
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

    /// How many panes are up: 2, 3 or 4.
    pub fn panes(&self) -> usize {
        2 + self.pins.len()
    }

    /// Pin `i`'s view in line with the active one, as [`follow`](Self::follow) does the reference's.
    pub fn follow_pin(
        &mut self,
        i: usize,
        act: &ViewState,
        act_dims: (u32, u32),
        act_pane: (f32, f32),
        pin_dims: (u32, u32),
        pin_pane: (f32, f32),
    ) {
        if self.linked {
            if let Some(pin) = self.pins.get_mut(i) {
                pin.view = linked_view(act, act_dims, act_pane, pin_dims, pin_pane, self.link);
            }
        }
    }

    /// The pictures of the panes other than the active one: the reference, then the pins.
    pub fn held(&self) -> Vec<ItemId> {
        std::iter::once(self.reference)
            .chain(self.pins.iter().map(|p| p.id))
            .collect()
    }

    /// `a`: the active picture `cur` (at `view`) is held as a new pane in the next free slot; the
    /// caller moves the active pane on. Refused at [`MAX_PANES`].
    pub fn pin(&mut self, cur: ItemId, view: ViewState) -> Result<(), String> {
        if self.panes() >= MAX_PANES {
            return Err(format!(
                "compare shows {MAX_PANES} panes at most (shift+a drops the active one)"
            ));
        }
        self.slots.push(self.panes());
        self.pins.push(Pin { id: cur, view });
        Ok(())
    }

    /// ctrl+tab: the active role moves to the pane in the next slot (round), the pictures staying
    /// where they are. The role there takes the active picture `cur` and its `view`; the returned
    /// picture and view are the new active pane's.
    pub fn next_pane(&mut self, cur: ItemId, view: ViewState) -> (ItemId, ViewState) {
        let n = self.panes();
        let from = self.slots[0];
        let to = (from + 1) % n;
        let role = self
            .slots
            .iter()
            .position(|s| *s == to)
            .expect("every slot holds a role");
        let got = if role == 1 {
            (
                std::mem::replace(&mut self.reference, cur),
                std::mem::replace(&mut self.view, view),
            )
        } else {
            let pin = &mut self.pins[role - 2];
            (
                std::mem::replace(&mut pin.id, cur),
                std::mem::replace(&mut pin.view, view),
            )
        };
        self.slots[0] = to;
        self.slots[role] = from;
        got
    }

    /// shift+a: the active pane goes, the pane in the next slot becomes active (its picture and
    /// view returned); the slots after the dropped one close up. Refused with two panes.
    pub fn drop_active(
        &mut self,
        cur: ItemId,
        view: ViewState,
    ) -> Result<(ItemId, ViewState), String> {
        if self.panes() <= 2 {
            return Err("compare needs two panes (d closes it)".to_string());
        }
        let gone = self.slots[0];
        let got = self.next_pane(cur, view);
        let role = self
            .slots
            .iter()
            .position(|s| *s == gone)
            .expect("the dropped slot holds the old active picture");
        self.remove_role(role);
        Ok(got)
    }

    /// A held picture left the list: its pane goes (the reference's place taken by the first pin).
    /// `false` when the reference went and no pin can take its place (compare closes).
    pub fn drop_held(&mut self, id: ItemId) -> bool {
        if let Some(i) = self.pins.iter().position(|p| p.id == id) {
            self.remove_role(2 + i);
            return true;
        }
        if self.reference == id {
            if self.pins.is_empty() {
                return false;
            }
            self.remove_role(1);
        }
        true
    }

    /// Take role `role` (1 = the reference, 2 + i = pin i) off the screen; a gone reference is
    /// replaced by the first pin; the slots close up.
    fn remove_role(&mut self, role: usize) {
        let gone = self.slots[role];
        if role == 1 {
            let first = self.pins.remove(0);
            self.reference = first.id;
            self.view = first.view;
            self.slots[1] = self.slots[2];
            self.slots.remove(2);
        } else {
            self.pins.remove(role - 2);
            self.slots.remove(role);
        }
        for s in &mut self.slots {
            if *s > gone {
                *s -= 1;
            }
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
    fn three_panes_sit_in_a_row_or_a_column_and_four_in_two_by_two() {
        let area = Pane::new(0.0, 0.0, 1204.0, 804.0);
        let row = layout(area, Split::SideBySide, 20.0, 3);
        assert_eq!(row.len(), 3);
        for (k, c) in row.iter().enumerate() {
            assert!(close(c.picture.w, 398.666_67), "{c:?}");
            assert!(close(c.picture.x, k as f32 * (398.666_67 + GAP)), "{c:?}");
            assert!(
                close(c.picture.h, 784.0) && close(c.strip.y, 784.0),
                "{c:?}"
            );
        }
        let col = layout(area, Split::Stacked, 20.0, 3);
        assert!(close(col[2].picture.y, 2.0 * (265.333_34 + GAP)), "{col:?}");
        let grid = layout(area, Split::Stacked, 20.0, 4); // the split does not matter for four
        let corners: Vec<(f32, f32)> = grid.iter().map(|c| (c.picture.x, c.picture.y)).collect();
        assert_eq!(
            corners,
            vec![(0.0, 0.0), (604.0, 0.0), (0.0, 404.0), (604.0, 404.0)]
        );
        assert!(grid
            .iter()
            .all(|c| close(c.picture.w, 600.0) && close(c.picture.h, 380.0)));
        // two panes are the old cells
        let two = layout(area, Split::SideBySide, 20.0, 2);
        assert_eq!(two, cells(area, Split::SideBySide, 20.0).to_vec());
        // three panoramas stack on a square screen
        let square = Pane::new(0.0, 0.0, 1416.0, 1416.0);
        assert_eq!(
            auto_split_of(square, 22.0, &[(4000, 1000); 3]),
            Split::Stacked
        );
    }

    #[test]
    fn pins_take_the_next_slots_and_ctrl_tab_moves_the_active_role_not_the_pictures() {
        let v = |z: f32| ViewState {
            zoom: z,
            ..ViewState::default()
        };
        let mut c = Compare::new(10); // the reference 10 in slot 1, the active pane in slot 0
        c.pin(20, v(2.0)).unwrap(); // slot 2
        c.pin(30, v(3.0)).unwrap(); // slot 3
        assert_eq!(c.panes(), 4);
        assert!(c.pin(40, v(4.0)).is_err(), "four at most");
        assert_eq!(c.slots, vec![0, 1, 2, 3]);
        // the active pane (slot 0) shows 40; ctrl+tab: slot 1 (the reference 10) becomes active
        let (id, view) = c.next_pane(40, v(4.0));
        assert_eq!((id, view.zoom), (10, 1.0));
        assert_eq!(
            (c.reference, c.view.zoom),
            (40, 4.0),
            "40 stays in slot 0, as the reference"
        );
        assert_eq!(c.slots, vec![1, 0, 2, 3]);
        // which picture is in which slot: unchanged
        let at = |c: &Compare, active: ItemId| -> Vec<ItemId> {
            let mut by_slot = vec![0; c.panes()];
            by_slot[c.slots[0]] = active;
            by_slot[c.slots[1]] = c.reference;
            for (i, p) in c.pins.iter().enumerate() {
                by_slot[c.slots[2 + i]] = p.id;
            }
            by_slot
        };
        assert_eq!(at(&c, 10), vec![40, 10, 20, 30]);
        let (id, _) = c.next_pane(10, v(1.0));
        assert_eq!(id, 20);
        assert_eq!(at(&c, 20), vec![40, 10, 20, 30]);
        let (id, _) = c.next_pane(20, v(2.0));
        let (id2, _) = c.next_pane(id, v(3.0));
        assert_eq!((id, id2), (30, 40), "round from slot 3 to slot 0");
        assert_eq!(at(&c, 40), vec![40, 10, 20, 30]);
    }

    #[test]
    fn shift_a_drops_the_active_pane_and_the_slots_close_up() {
        let mut c = Compare::new(10);
        c.pin(20, ViewState::default()).unwrap();
        c.pin(30, ViewState::default()).unwrap();
        // 4 panes: active 40 in slot 0, 10 / 20 / 30 in slots 1 / 2 / 3; drop 40
        let (id, _) = c.drop_active(40, ViewState::default()).unwrap();
        assert_eq!(id, 10, "the next slot's picture is active");
        assert_eq!(c.panes(), 3);
        assert_eq!(c.slots[0], 0, "slot 1 closed up to 0");
        let mut by_slot = vec![0; 3];
        by_slot[c.slots[0]] = 10;
        by_slot[c.slots[1]] = c.reference;
        by_slot[c.slots[2]] = c.pins[0].id;
        assert_eq!(
            by_slot,
            vec![10, 20, 30],
            "the reference's place taken by the first pin"
        );
        c.drop_active(10, ViewState::default()).unwrap();
        assert_eq!(c.panes(), 2);
        assert!(
            c.drop_active(20, ViewState::default()).is_err(),
            "two panes stay"
        );
        // a held picture leaving the list
        let mut c = Compare::new(10);
        c.pin(20, ViewState::default()).unwrap();
        assert!(c.drop_held(20));
        assert_eq!((c.panes(), c.slots.clone()), (2, vec![0, 1]));
        assert!(!c.drop_held(10), "the reference alone: compare closes");
    }

    #[test]
    fn a_pin_follows_the_active_view_while_linked() {
        let mut c = Compare::new(10);
        c.pin(20, ViewState::default()).unwrap();
        let act = ViewState {
            zoom: 2.0,
            ..ViewState::default()
        };
        c.follow_pin(
            0,
            &act,
            (600, 400),
            (600.0, 400.0),
            (1200, 800),
            (600.0, 400.0),
        );
        assert!(
            close(c.pins[0].view.zoom, 2.0),
            "same region: the same fit-relative zoom"
        );
        c.linked = false;
        c.follow_pin(
            0,
            &ViewState::default(),
            (600, 400),
            (600.0, 400.0),
            (1200, 800),
            (600.0, 400.0),
        );
        assert!(
            close(c.pins[0].view.zoom, 2.0),
            "unlinked: the pin keeps its view"
        );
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
