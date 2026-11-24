//! Plain view math, toolkit-agnostic (no egui types). A front-end maps these onto its own vectors.

/// How the image is scaled to the viewport, before the user's zoom multiplier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScaleMode {
    /// Fit entirely inside the viewport (letterboxed) - the default.
    #[default]
    Fit,
    /// Fill the viewport (cover; may crop).
    Fill,
    /// 1:1 pixels (100%).
    Actual,
    /// Fit to the viewport width.
    Width,
    /// Fit to the viewport height.
    Height,
}

impl ScaleMode {
    /// The modes in cycle order - what the `0` / `shift+0` keys step through.
    pub const CYCLE: [ScaleMode; 5] = [
        ScaleMode::Fit,
        ScaleMode::Actual,
        ScaleMode::Width,
        ScaleMode::Height,
        ScaleMode::Fill,
    ];

    /// The next mode in [`CYCLE`](Self::CYCLE), wrapping.
    pub fn next(self) -> ScaleMode {
        let i = Self::CYCLE.iter().position(|&m| m == self).unwrap_or(0);
        Self::CYCLE[(i + 1) % Self::CYCLE.len()]
    }

    /// The previous mode in [`CYCLE`](Self::CYCLE), wrapping.
    pub fn prev(self) -> ScaleMode {
        let i = Self::CYCLE.iter().position(|&m| m == self).unwrap_or(0);
        Self::CYCLE[(i + Self::CYCLE.len() - 1) % Self::CYCLE.len()]
    }
}

/// The base scale for `mode`, before the user's zoom multiplier. `img_*` are the (rotation-adjusted) image
/// dimensions; `area_*` the viewport. Returns 1.0 for a degenerate image.
pub fn base_scale(mode: ScaleMode, img_w: u32, img_h: u32, area_w: f32, area_h: f32) -> f32 {
    if img_w == 0 || img_h == 0 {
        return 1.0;
    }
    let sw = area_w / img_w as f32;
    let sh = area_h / img_h as f32;
    match mode {
        ScaleMode::Fit => sw.min(sh),
        ScaleMode::Fill => sw.max(sh),
        ScaleMode::Actual => 1.0,
        ScaleMode::Width => sw,
        ScaleMode::Height => sh,
    }
}

/// Fit-to-window scale (== `base_scale(ScaleMode::Fit, ...)`).
pub fn fit_scale(img_w: u32, img_h: u32, area_w: f32, area_h: f32) -> f32 {
    base_scale(ScaleMode::Fit, img_w, img_h, area_w, area_h)
}

/// blik-strip-v1 (D-156, D-174), shared with a media library organizer: a picture is a tall strip when, on its displayed
/// size and in integers, `height >= 3 * width` and `height >= 3000`. No width = never a strip.
pub fn is_strip(width: u32, height: u32) -> bool {
    width > 0 && u64::from(height) >= 3 * u64::from(width) && height >= 3000
}

/// How far the strip's centre may move from the viewport's centre, up or down: half of what does not
/// fit. 0 when the picture is no taller than the viewport.
pub fn strip_pan_limit(shown_h: f32, area_h: f32) -> f32 {
    ((shown_h - area_h) / 2.0).max(0.0)
}

/// One PgDn / PgUp / Space step in a strip (D-177): a screen less a tenth, so a line of the last
/// screen stays on the next one.
pub fn strip_page(area_h: f32) -> f32 {
    area_h * 0.9
}

/// One slideshow interval's step down a strip (D-191): three quarters of the window, the owner's
/// share (PgDn keeps `strip_page`).
pub fn strip_slide_step(area_h: f32) -> f32 {
    area_h * 0.75
}

/// One tile of a strip taller than the GPU's texture limit (T-115, D-178, spike S21): it draws the source
/// rows `y0..y1` and its texture holds `t0..t1`, which adds `overlap` rows of each neighbour so the linear
/// filter at the tile's edge reads the real next row (S21: 5 levels off at the seam without them, 1 with).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TileRows {
    pub y0: u32,
    pub y1: u32,
    pub t0: u32,
    pub t1: u32,
}

/// Cuts a picture `height` rows tall into tiles of `tile` rows (the last one shorter), each holding
/// `overlap` extra rows on each side where there is a neighbour. Empty for a zero height or tile.
pub fn strip_tiles(height: u32, tile: u32, overlap: u32) -> Vec<TileRows> {
    let mut out = Vec::new();
    if tile == 0 {
        return out;
    }
    let mut y0 = 0;
    while y0 < height {
        let y1 = y0.saturating_add(tile).min(height);
        out.push(TileRows {
            y0,
            y1,
            t0: y0.saturating_sub(overlap),
            t1: y1.saturating_add(overlap).min(height),
        });
        y0 = y1;
    }
    out
}

/// The tiles to keep on the GPU while source rows `top..bottom` are in view: those that show any of
/// them plus one on each side (D-178), as an inclusive index range; `None` without tiles.
pub fn tiles_near(tiles: &[TileRows], top: f32, bottom: f32) -> Option<(usize, usize)> {
    let last = tiles.len().checked_sub(1)?;
    let first_in = tiles.iter().position(|t| t.y1 as f32 > top).unwrap_or(last);
    let last_in = tiles
        .iter()
        .rposition(|t| (t.y0 as f32) < bottom)
        .unwrap_or(0)
        .max(first_in);
    Some((first_in.saturating_sub(1), (last_in + 1).min(last)))
}

/// The scale mode, zoom multiplier, pan, and view rotation the viewer holds on top of the base scale.
/// `zoom` multiplies the mode's base scale (1.0 = exactly the mode); `pan` is the pixel offset of the image
/// center from the viewport center; `rotation_quarters` is 0..3 clockwise 90-degree steps applied ON TOP of
/// the image's baked-in EXIF orientation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewState {
    pub mode: ScaleMode,
    pub zoom: f32,
    pub pan: (f32, f32),
    pub rotation_quarters: u8,
}

impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            mode: ScaleMode::Fit,
            zoom: 1.0,
            pan: (0.0, 0.0),
            rotation_quarters: 0,
        }
    }
}

impl ViewState {
    /// Back to fit-to-window, centered, unrotated, 1x - the "make it sane again" reset.
    pub fn reset(&mut self) {
        *self = ViewState::default();
    }

    /// Multiply the zoom, clamped to a sane viewer range.
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(0.05, 50.0);
    }

    /// Zoom by `factor` while keeping the point at screen offset `anchor` (measured from the viewport center,
    /// in pixels - i.e. `cursor - viewport_center`) fixed on screen. This is zoom-to-cursor: the pixel under
    /// the mouse stays put as you scroll-zoom. `anchor == (0,0)` is center-anchored (same as [`zoom_by`]).
    ///
    /// The image center sits at `viewport_center + pan`, so the anchor's offset from the image center is
    /// `anchor - pan`; that offset scales with the zoom, so to hold the anchor fixed as the applied ratio is
    /// `r`, pan absorbs the change: `pan' = anchor*(1-r) + pan*r`. `r` is taken from the ACTUAL zoom change
    /// (so hitting the clamp cleanly leaves pan untouched). Rotation needs no special-casing - the anchor is
    /// screen-space and rotation is a rigid turn about the image center, which this never moves off-anchor.
    pub fn zoom_at(&mut self, factor: f32, anchor: (f32, f32)) {
        let before = self.zoom;
        self.zoom_by(factor);
        let ratio = self.zoom / before;
        self.pan.0 = anchor.0 * (1.0 - ratio) + self.pan.0 * ratio;
        self.pan.1 = anchor.1 * (1.0 - ratio) + self.pan.1 * ratio;
    }

    /// A strip scrolled by `down` pixels (negative = up), kept inside `limit` (`strip_pan_limit`).
    /// The image centre sits at viewport centre + pan, so showing lower parts lowers `pan.1`.
    pub fn strip_scroll(&mut self, down: f32, limit: f32) {
        self.pan.1 = (self.pan.1 - down).clamp(-limit, limit);
    }

    /// The strip's top (`top`) or bottom in view.
    pub fn strip_end(&mut self, top: bool, limit: f32) {
        self.pan.1 = if top { limit } else { -limit };
    }

    /// Whether the strip's top / bottom edge is in view (half a pixel of slack).
    pub fn strip_at_end(&self, top: bool, limit: f32) -> bool {
        if top {
            self.pan.1 >= limit - 0.5
        } else {
            self.pan.1 <= -limit + 0.5
        }
    }

    /// Add to the pan offset.
    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        self.pan.0 += dx;
        self.pan.1 += dy;
    }

    /// Switch scale mode and reset the zoom multiplier (so the mode is exact); keeps pan + rotation.
    pub fn set_mode(&mut self, mode: ScaleMode) {
        self.mode = mode;
        self.zoom = 1.0;
    }

    /// Step to the next scale mode in the cycle (the `0` key).
    pub fn cycle_mode(&mut self) {
        self.set_mode(self.mode.next());
    }

    /// Step to the previous scale mode in the cycle (`shift+0`).
    pub fn cycle_mode_rev(&mut self) {
        self.set_mode(self.mode.prev());
    }

    /// Rotate the view 90 degrees clockwise.
    pub fn rotate_cw(&mut self) {
        self.rotation_quarters = (self.rotation_quarters + 1) % 4;
    }

    /// Rotate the view 90 degrees counter-clockwise.
    pub fn rotate_ccw(&mut self) {
        self.rotation_quarters = (self.rotation_quarters + 3) % 4;
    }

    /// Whether the current rotation swaps width and height (90 or 270 degrees).
    pub fn rotation_swaps_axes(&self) -> bool {
        self.rotation_quarters % 2 == 1
    }
}

/// T-333 (D-341 R3, `[view] remember = "session"`): each picture's zoom, pan, scale mode and view
/// rotation, kept for the session when the viewer leaves it and given back when it returns. Memory
/// only (no per-picture store, O-5). A picture whose file changed meanwhile (its size or mtime,
/// `sharpness::Stamp`) gets no old view back, and its entry goes.
#[derive(Debug, Default)]
pub struct ViewMemory {
    kept: std::collections::HashMap<std::path::PathBuf, (crate::sharpness::Stamp, ViewState)>,
}

impl ViewMemory {
    /// The viewer leaves `path` showing `view`. A view at its default, or a file that cannot be
    /// read (`stamp` None: moved, trashed), keeps nothing, and any earlier entry goes.
    pub fn keep(
        &mut self,
        path: &std::path::Path,
        stamp: Option<crate::sharpness::Stamp>,
        view: ViewState,
    ) {
        match stamp {
            Some(stamp) if view != ViewState::default() => {
                self.kept.insert(path.to_path_buf(), (stamp, view));
            }
            _ => {
                self.kept.remove(path);
            }
        }
    }

    /// The view kept for `path` when its file is the same as then (`stamp`); an entry whose file
    /// changed goes.
    pub fn recall(
        &mut self,
        path: &std::path::Path,
        stamp: Option<crate::sharpness::Stamp>,
    ) -> Option<ViewState> {
        let (then, view) = *self.kept.get(path)?;
        if stamp == Some(then) {
            Some(view)
        } else {
            self.kept.remove(path);
            None
        }
    }

    /// How many pictures have a kept view.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.kept.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turned_and_zoomed() -> ViewState {
        let mut v = ViewState::default();
        v.zoom_by(2.0);
        v.pan_by(30.0, -12.0);
        v.rotation_quarters = 1;
        v
    }

    #[test]
    fn memory_gives_a_kept_view_back_for_the_same_file() {
        let d = std::env::temp_dir().join(format!("blik-viewmem-{}", std::process::id()));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.png"), d.join("b.png"));
        std::fs::write(&a, b"one").unwrap();
        std::fs::write(&b, b"two").unwrap();
        let stamp = |p: &std::path::Path| crate::sharpness::Stamp::of(p);
        let mut mem = ViewMemory::default();
        let v = turned_and_zoomed();
        mem.keep(&a, stamp(&a), v);
        // b left at the default view keeps nothing
        mem.keep(&b, stamp(&b), ViewState::default());
        assert_eq!(mem.len(), 1);
        assert_eq!(mem.recall(&a, stamp(&a)), Some(v));
        assert_eq!(mem.recall(&b, stamp(&b)), None);
        // given back again on the next return: a recall does not use it up
        assert_eq!(mem.recall(&a, stamp(&a)), Some(v));
        // back at fit (Command::Fit) and left again: the entry goes
        mem.keep(&a, stamp(&a), ViewState::default());
        assert!(mem.is_empty());
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn memory_drops_a_view_whose_file_changed_or_went() {
        let d = std::env::temp_dir().join(format!("blik-viewmem2-{}", std::process::id()));
        crate::testutil::remove_tree(&d);
        std::fs::create_dir_all(&d).unwrap();
        let a = d.join("a.png");
        std::fs::write(&a, b"one").unwrap();
        let stamp = |p: &std::path::Path| crate::sharpness::Stamp::of(p);
        let mut mem = ViewMemory::default();
        mem.keep(&a, stamp(&a), turned_and_zoomed());
        // rewritten (alt+r on disk, another tool): a new size, so a new stamp
        std::fs::write(&a, b"one, turned").unwrap();
        assert_eq!(mem.recall(&a, stamp(&a)), None);
        assert!(mem.is_empty(), "the stale entry went");
        // a file moved away while shown keeps nothing
        mem.keep(&a, stamp(&a), turned_and_zoomed());
        std::fs::remove_file(&a).unwrap();
        mem.keep(&a, stamp(&a), turned_and_zoomed());
        assert!(mem.is_empty());
        crate::testutil::remove_tree(&d);
    }

    #[test]
    fn strip_tiles_cut_rows_overlap_and_a_short_last_tile() {
        let t = strip_tiles(10000, 4096, 1);
        assert_eq!(
            t,
            vec![
                TileRows {
                    y0: 0,
                    y1: 4096,
                    t0: 0,
                    t1: 4097
                },
                TileRows {
                    y0: 4096,
                    y1: 8192,
                    t0: 4095,
                    t1: 8193
                },
                TileRows {
                    y0: 8192,
                    y1: 10000,
                    t0: 8191,
                    t1: 10000
                },
            ]
        );
        // every row drawn exactly once, every texture within the limit
        assert!(t.windows(2).all(|w| w[0].y1 == w[1].y0));
        assert!(t.iter().all(|r| r.t1 - r.t0 <= 4096 + 2));
        assert_eq!(
            strip_tiles(4096, 4096, 1),
            vec![TileRows {
                y0: 0,
                y1: 4096,
                t0: 0,
                t1: 4096
            }]
        );
        assert!(strip_tiles(0, 4096, 1).is_empty());
        assert!(strip_tiles(100, 0, 1).is_empty());
        assert_eq!(strip_tiles(32000, 4096, 1).len(), 8);
    }

    #[test]
    fn tiles_near_keeps_the_view_and_one_each_side() {
        let t = strip_tiles(32000, 4096, 1);
        // the top: tile 0 in view, tile 1 kept as the neighbour below
        assert_eq!(tiles_near(&t, 0.0, 1400.0), Some((0, 1)));
        // across the first seam: tiles 0 and 1 in view, 2 below
        assert_eq!(tiles_near(&t, 3500.0, 4500.0), Some((0, 2)));
        // the middle: one tile in view, its two neighbours
        assert_eq!(tiles_near(&t, 13000.0, 14000.0), Some((2, 4)));
        // the bottom: the last tile and the one above
        assert_eq!(tiles_near(&t, 31000.0, 32000.0), Some((6, 7)));
        // a seam exactly at the view's edge does not pull the tile below in as "in view"
        assert_eq!(tiles_near(&t, 0.0, 4096.0), Some((0, 1)));
        assert_eq!(tiles_near(&[], 0.0, 10.0), None);
    }

    #[test]
    fn base_scale_modes() {
        // 100x100 image in a 200x400 viewport: sw=2, sh=4.
        let f = |m| base_scale(m, 100, 100, 200.0, 400.0);
        assert!((f(ScaleMode::Fit) - 2.0).abs() < 1e-6);
        assert!((f(ScaleMode::Fill) - 4.0).abs() < 1e-6);
        assert!((f(ScaleMode::Actual) - 1.0).abs() < 1e-6);
        assert!((f(ScaleMode::Width) - 2.0).abs() < 1e-6);
        assert!((f(ScaleMode::Height) - 4.0).abs() < 1e-6);
    }

    #[test]
    fn scale_mode_cycle_wraps_both_ways() {
        // Forward through all five, wrapping back to Fit.
        let mut m = ScaleMode::Fit;
        for expected in [
            ScaleMode::Actual,
            ScaleMode::Width,
            ScaleMode::Height,
            ScaleMode::Fill,
            ScaleMode::Fit,
        ] {
            m = m.next();
            assert_eq!(m, expected);
        }
        // Reverse wraps the other way.
        assert_eq!(ScaleMode::Fit.prev(), ScaleMode::Fill);
        assert_eq!(ScaleMode::Actual.prev(), ScaleMode::Fit);
    }

    #[test]
    fn zoom_at_keeps_the_anchor_fixed() {
        // Zoom 2x at a point 100px right of center: to hold it, the image center shifts left by 100.
        let mut v = ViewState::default();
        v.zoom_at(2.0, (100.0, 0.0));
        assert!((v.zoom - 2.0).abs() < 1e-6);
        assert!((v.pan.0 - (-100.0)).abs() < 1e-4, "pan.x = {}", v.pan.0);
        assert!((v.pan.1 - 0.0).abs() < 1e-4);
        // Anchoring at the center is exactly center-zoom: pan stays put.
        let mut c = ViewState::default();
        c.zoom_at(3.0, (0.0, 0.0));
        assert_eq!(c.pan, (0.0, 0.0));
        // At the zoom clamp the ratio is 1, so pan is untouched (no phantom drift).
        let mut m = ViewState {
            zoom: 50.0,
            pan: (7.0, -3.0),
            ..Default::default()
        };
        m.zoom_at(4.0, (200.0, 200.0));
        assert_eq!(m.pan, (7.0, -3.0));
        assert!((m.zoom - 50.0).abs() < 1e-6);
    }

    #[test]
    fn rotation_wraps_and_swaps() {
        let mut v = ViewState::default();
        v.rotate_ccw();
        assert_eq!(v.rotation_quarters, 3);
        assert!(v.rotation_swaps_axes());
        v.rotate_cw();
        assert_eq!(v.rotation_quarters, 0);
        assert!(!v.rotation_swaps_axes());
    }

    /// The shared test sizes of blik-strip-v1 (D-174, TASKS T-085), the same table a media library organizer runs.
    #[test]
    fn strip_rule_matches_the_shared_table() {
        let table = [
            (1000, 3000, true),
            (1000, 2999, false),
            (999, 2999, false),
            (1001, 3000, false),
            (1600, 4800, true),
            (1600, 4799, false),
            (800, 2400, false),
            (800, 12000, true),
            (1080, 2340, false),
            (4000, 3000, false),
            (1, 3000, true),
            (0, 3000, false),
        ];
        for (w, h, want) in table {
            assert_eq!(is_strip(w, h), want, "{w} x {h}");
        }
    }

    #[test]
    fn a_slideshow_walks_a_strip_in_quarters_to_its_bottom() {
        // a 10 000 px strip in a 1 000 px window: 9 000 px to walk, 750 a step = 12 steps
        let limit = strip_pan_limit(10_000.0, 1_000.0);
        let mut v = ViewState::default();
        v.strip_end(true, limit);
        let mut steps = 0;
        while !v.strip_at_end(false, limit) {
            v.strip_scroll(strip_slide_step(1_000.0), limit);
            steps += 1;
            assert!(steps <= 12, "never more steps than the height needs");
        }
        assert_eq!(steps, 12);
        assert_eq!(v.pan.1, -limit);
        // an uneven height: the last step stops at the bottom, never past it
        let limit = strip_pan_limit(3_100.0, 1_000.0);
        v.strip_end(true, limit);
        for _ in 0..2 {
            v.strip_scroll(strip_slide_step(1_000.0), limit);
        }
        assert!(!v.strip_at_end(false, limit));
        v.strip_scroll(strip_slide_step(1_000.0), limit);
        assert!(v.strip_at_end(false, limit));
        assert_eq!(v.pan.1, -limit);
        assert!(strip_slide_step(1_000.0) < strip_page(1_000.0));
    }

    #[test]
    fn strip_scrolling_stays_inside_the_ends() {
        let limit = strip_pan_limit(10_000.0, 1_000.0);
        assert_eq!(limit, 4_500.0);
        assert_eq!(strip_pan_limit(800.0, 1_000.0), 0.0);
        let mut v = ViewState::default();
        v.strip_end(true, limit);
        assert!(v.strip_at_end(true, limit));
        v.strip_scroll(strip_page(1_000.0), limit);
        assert_eq!(v.pan.1, 3_600.0);
        for _ in 0..20 {
            v.strip_scroll(strip_page(1_000.0), limit);
        }
        assert_eq!(v.pan.1, -limit, "never past the bottom");
        assert!(v.strip_at_end(false, limit));
        v.strip_scroll(-1e9, limit);
        assert_eq!(v.pan.1, limit, "never past the top");
    }
}
