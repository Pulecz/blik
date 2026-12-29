//! blik's look in one place (T-309, DESIGN 35.2): the palette's roles as egui colours, the colours
//! that belong to no theme (the checkerboard, the histogram's channels, the first-run sketches, the
//! tree's row states), the type scale, the plates' alphas and the spacing steps. Every paint site in
//! crates/blik/src reads its colours and sizes from here: `tests::no_typed_style_outside_this_module`
//! fails on a `Color32::from_*`, a `FontId::*` or a `RichText` size with a number anywhere else, and
//! clippy.toml's list refuses every colour constructor outside this file (T-470).
//!
//! T-309's first commit named the values blik drew with (the ui-shots set pixel-equal); its second
//! folded the sizes 12, 14 and 15 into the scale's 11 / 13 / 18 and the plates' alphas into 235
//! (D-324).
#![expect(
    clippy::disallowed_methods,
    reason = "the one module where a colour is made from numbers"
)]

use blik_core::config::Palette;
use eframe::egui::{self, Color32, FontId};

/// A palette role (RGB bytes from blik-core's `[colors]`) as an egui colour.
pub fn color(rgb: [u8; 3]) -> Color32 {
    Color32::from_rgb(rgb[0], rgb[1], rgb[2])
}

/// The text role, on a plate or panel.
pub fn text(p: &Palette) -> Color32 {
    color(p.text)
}

/// The dim text role, a line centred on the canvas.
pub fn dim_text(p: &Palette) -> Color32 {
    color(p.dim_text)
}

/// The faint text role: the tree's header and counts while it is not focused (T-310).
pub fn faint_text(p: &Palette) -> Color32 {
    color(p.faint_text)
}

/// A failure's and a refusal's amber, and a control that takes a file away (T-445).
pub fn alert(p: &Palette) -> Color32 {
    color(p.alert)
}

/// egui's own widgets from the palette (T-310): menus, dialogs, the help and the panels take the
/// panel colour, plain labels the faint text; a button's, a row's and a line's states come from
/// `Palette::states` on that panel (T-441, D-407), their words are the text role. Applied to every
/// egui theme, so a desktop that asks for light changes nothing.
pub fn apply_visuals(style: &mut egui::Style, p: &Palette) {
    let v = &mut style.visuals;
    let panel = color(p.panel_background);
    let s = p.states(p.panel_background);
    let (hover, pressed, divider) = (color(s.hover), color(s.pressed), color(s.divider));
    v.panel_fill = panel;
    v.window_fill = panel;
    v.window_stroke.color = divider;
    // egui's own menus and combo lists take one layer: the wide one
    v.popup_shadow = Level::Menu.shadows()[0];
    v.window_shadow = Level::Dialog.shadows()[0];
    v.hyperlink_color = color(p.accent);
    v.warn_fg_color = alert(p);
    v.selection.bg_fill = color(s.selected);
    v.selection.stroke.color = text(p);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = panel;
    w.noninteractive.weak_bg_fill = panel;
    w.noninteractive.bg_stroke.color = divider;
    w.noninteractive.fg_stroke.color = faint_text(p);
    // `weak_bg_fill` is a button's fill, `bg_fill` a checkbox's: one step stronger, it is small
    for (state, button, check, edge) in [
        (&mut w.inactive, color(s.rest), hover, divider),
        (&mut w.hovered, hover, pressed, color(s.hover_edge)),
        (&mut w.active, pressed, pressed, text(p)),
        (&mut w.open, hover, hover, divider),
    ] {
        state.weak_bg_fill = button;
        state.bg_fill = check;
        state.bg_stroke.color = edge;
        state.fg_stroke.color = text(p);
    }
}

// --- elevation (T-443, D-410) ---

/// How far a surface floats over the window: its shadow follows from it. A line on its plate
/// (`plated`), a panel and a bar lie flat and have none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    /// A list that belongs to what it opened from: a more list, the floating menu bar.
    Menu,
    /// A box in the middle of the window that owns the keyboard.
    Dialog,
}

impl Level {
    /// The shadow's layers, the wide soft one first, the close one that draws the edge second.
    pub const fn shadows(self) -> [egui::Shadow; 2] {
        const fn layer(down: i8, blur: u8, black: u8) -> egui::Shadow {
            egui::Shadow {
                offset: [0, down],
                blur,
                spread: 0,
                color: Color32::from_black_alpha(black),
            }
        }
        match self {
            Level::Menu => [layer(6, 16, 70), layer(1, 4, 90)],
            Level::Dialog => [layer(18, 48, 110), layer(3, 10, 110)],
        }
    }
}

/// `content` in a box that floats at `level` with both layers of its shadow. `front` is the box
/// itself (its fill, edge and margins), its own shadow replaced.
pub fn floating<R>(
    ui: &mut egui::Ui,
    level: Level,
    front: egui::Frame,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let [wide, close] = level.shadows();
    let r = egui::Frame::new()
        .corner_radius(front.corner_radius)
        .shadow(wide)
        .show(ui, |ui| front.shadow(close).show(ui, content).inner);
    egui::InnerResponse::new(r.inner, r.response)
}

/// A dialog: `content` in the middle of the window over a dimmed ground, at `Level::Dialog`. Every
/// box that owns the keyboard goes through here (clippy.toml refuses `egui::Modal::new` elsewhere).
pub fn modal<R>(
    ctx: &egui::Context,
    id: egui::Id,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::ModalResponse<R> {
    egui::Modal::new(id)
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let front = egui::Frame::popup(ui.style());
            floating(ui, Level::Dialog, front, content).inner
        })
}

/// A dialog that fills `rect` and places its parts by itself (T-627), so that nothing of it is laid out in last frame's
/// size. The content gets what is inside its edge. It does not fade in: it shows a picked theme at once.
pub fn modal_in<R>(
    ctx: &egui::Context,
    id: egui::Id,
    rect: egui::Rect,
    content: impl FnOnce(&mut egui::Ui, egui::Rect) -> R,
) -> egui::ModalResponse<R> {
    let area = egui::Area::new(id)
        .kind(egui::UiKind::Modal)
        .sense(egui::Sense::hover())
        .order(egui::Order::Foreground)
        .fixed_pos(rect.min)
        .fade_in(false);
    egui::Modal::new(id)
        .area(area)
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let front = list_frame(ui).inner_margin(0.0);
            let inside = rect.size() - front.total_margin().sum();
            floating(ui, Level::Dialog, front, |ui| {
                let (rect, _) = ui.allocate_exact_size(inside, egui::Sense::hover());
                content(ui, rect)
            })
            .inner
        })
}

/// A list at `at` that owns every click while it is open and dims nothing: a controller's menu over a
/// video (T-552), the words of a setting. `pad` is the room inside its frame; the content gets the frame's margins in all.
pub fn modal_list<R>(
    ctx: &egui::Context,
    id: egui::Id,
    at: egui::Pos2,
    pad: f32,
    content: impl FnOnce(&mut egui::Ui, egui::Vec2) -> R,
) -> egui::ModalResponse<R> {
    let area = egui::Area::new(id)
        .kind(egui::UiKind::Modal)
        .sense(egui::Sense::hover())
        .order(egui::Order::Foreground)
        .fixed_pos(at);
    egui::Modal::new(id)
        .area(area)
        .backdrop_color(Color32::TRANSPARENT)
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let front = list_frame(ui).inner_margin(pad);
            let around = front.total_margin().sum();
            floating(ui, Level::Menu, front, |ui| content(ui, around)).inner
        })
}

/// The frame of a list at `Level::Menu` (`floating` gives it its shadow): a tile's more list.
pub fn list_frame(ui: &egui::Ui) -> egui::Frame {
    egui::Frame::popup(ui.style())
}

// --- the type scale (points at scale 1.0) ---

/// Counters and second lines: the tree's picture counts and targets line, a swatch's share.
pub const SMALL: f32 = 11.0;
/// Plates, the panel, the tree's rows, the badges, the compare strips, a collage cell's line, the
/// crop's size, a drag's label, a clip screen's label (D-324: 12 / 14 / 15 folded in).
pub const BODY: f32 = 13.0;
/// The `i` panel's name of the picture, and the line under it (T-506).
pub const TITLE: f32 = 15.0;
pub const SUB: f32 = 12.0;
/// A centred message, the IPC text panels, the toolbar's icons.
pub const LARGE: f32 = 18.0;
/// A comic book's mark on its cover in the viewer: an icon's size, not the type scale's (T-183;
/// the grid's scales with its cell, 10 to 15).
pub const BOOK_MARK: f32 = 16.0;

/// Words at `size`.
pub fn prop(size: f32) -> FontId {
    FontId::proportional(size)
}

/// Numbers, keys and paths at `size`.
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

/// What a text is typed on: the panel's colour toward black.
pub fn field_ground(p: &Palette) -> Color32 {
    color(blik_core::config::blend(p.panel_background, [0; 3], 0.35))
}

/// The row of a page that the pointer or the keys are on: fainter than the buttons that stand on it.
pub fn row_ground(p: &Palette) -> Color32 {
    color(blik_core::config::blend(p.panel_background, p.text, 0.06))
}

// --- plates ---

/// The plates' one alpha (D-150, D-324): the status line's, the book plate's, the `i` panel's
/// (T-304), the compare strips', the IPC text panels', a drag's label.
pub const PLATE_ALPHA: u8 = 235;

/// A plate's fill: the palette's panel colour at the plates' alpha.
pub fn plate(p: &Palette) -> Color32 {
    plate_on(p.panel_background)
}

/// A plate's fill on the panel colour `rgb` (a caller that holds the role, not the palette).
pub fn plate_on([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, PLATE_ALPHA)
}

/// Words on a plate (D-150, T-455): anchored at `at` by `anchor`, the plate a little wider than they
/// are. Returns the plate's rectangle. A line over a picture or on the canvas goes through here, so
/// it reads in every theme, the mid-grey one included.
pub fn plated(
    painter: &egui::Painter,
    at: egui::Pos2,
    anchor: egui::Align2,
    words: impl ToString,
    font: FontId,
    ink: Color32,
    p: &Palette,
) -> egui::Rect {
    let galley = painter.layout_no_wrap(words.to_string(), font, ink);
    let rect = anchor.anchor_size(at, galley.size());
    let on = rect.expand2(egui::vec2(6.0, 3.0));
    painter.rect_filled(on, 3.0, plate(p));
    painter.galley(rect.min, galley, ink);
    on
}

/// A line of parts on one plate, each in its own ink, its bottom left corner at `at` (the crop's line); it
/// wraps at `width`.
pub fn plated_words(
    painter: &egui::Painter,
    at: egui::Pos2,
    words: &[(String, Color32)],
    width: f32,
    p: &Palette,
) -> egui::Rect {
    let mut job = egui::text::LayoutJob::default();
    job.wrap.max_width = width;
    for (i, (word, ink)) in words.iter().enumerate() {
        let gap = if i == 0 { 0.0 } else { 16.0 };
        job.append(word, gap, egui::TextFormat::simple(prop(BODY), *ink));
    }
    let galley = painter.layout_job(job);
    let rect = egui::Align2::LEFT_BOTTOM.anchor_size(at, galley.size());
    let on = rect.expand2(egui::vec2(8.0, 4.0));
    let on = on.translate(egui::vec2(at.x - on.min.x, at.y - on.max.y));
    painter.rect_filled(on, 3.0, plate(p));
    painter.galley(on.min + egui::vec2(8.0, 4.0), galley, text(p));
    on
}

/// What a picture on its way shows after its silent second (T-450): an hourglass and `words` on a
/// plate. It is still, so a waiting window draws no frames.
pub fn waiting(
    painter: &egui::Painter,
    at: egui::Pos2,
    words: impl ToString,
    p: &Palette,
) -> egui::Rect {
    let ink = dim_text(p);
    let galley = painter.layout_no_wrap(words.to_string(), prop(LARGE), ink);
    let mark = egui::vec2(LARGE * 0.6, LARGE * 0.9);
    let gap = 10.0;
    let size = egui::vec2(mark.x + gap + galley.size().x, galley.size().y);
    let rect = egui::Align2::CENTER_CENTER.anchor_size(at, size);
    let on = rect.expand2(egui::vec2(8.0, 4.0));
    painter.rect_filled(on, 3.0, plate(p));
    hourglass(
        painter,
        egui::pos2(rect.min.x + mark.x / 2.0, rect.center().y),
        mark,
        ink,
    );
    painter.galley(rect.min + egui::vec2(mark.x + gap, 0.0), galley, ink);
    on
}

/// An hourglass of `size` around `c`: two triangles that meet in the middle, a bar above and below.
pub fn hourglass(painter: &egui::Painter, c: egui::Pos2, size: egui::Vec2, ink: Color32) {
    let (w, h) = (size.x / 2.0, size.y / 2.0);
    for up in [-1.0, 1.0] {
        painter.add(egui::Shape::convex_polygon(
            vec![
                c,
                c + egui::vec2(-w * 0.8, up * h * 0.85),
                c + egui::vec2(w * 0.8, up * h * 0.85),
            ],
            ink,
            egui::Stroke::NONE,
        ));
        painter.line_segment(
            [
                c + egui::vec2(-w, up * h * 0.95),
                c + egui::vec2(w, up * h * 0.95),
            ],
            egui::Stroke::new((h * 0.16).max(1.0), ink),
        );
    }
}

/// The label dots of the filter's bar, in `query::LABELS`' order.
pub const LABEL_INKS: [Color32; 5] = [
    Color32::from_rgb(224, 82, 82),
    Color32::from_rgb(226, 190, 60),
    Color32::from_rgb(84, 176, 96),
    Color32::from_rgb(84, 144, 232),
    Color32::from_rgb(164, 108, 214),
];

/// The IPC text panels' plate.
pub const OSD_PLATE: Color32 = Color32::from_black_alpha(PLATE_ALPHA);
/// The IPC text panels' text.
pub const OSD_TEXT: Color32 = Color32::from_gray(240);
/// The tree's drag label plate.
pub const DRAG_PLATE: Color32 = Color32::from_rgba_unmultiplied_const(30, 90, 160, PLATE_ALPHA);

// --- shades over a picture ---

/// The track under a progress line, the picture slideshow's and a video tile's timeline and volume:
/// uosc's `opacity=timeline=0.9` of black (uosc 5.13's default, D-369).
pub const PROGRESS_TRACK: Color32 = Color32::from_black_alpha(230);
/// A progress line's fill unless `[view] slideshow_progress_color` picks one.
pub const PROGRESS_FILL: [u8; 3] = [255, 255, 255];
/// A muted tile's volume fill (T-369).
pub const PROGRESS_MUTED: Color32 = Color32::from_gray(120);

// --- a video tile's own controls (T-479, T-473, T-480, T-472; DESIGN 40.11, D-403) ---

/// The strip along a tile's bottom: its bar, 60 % black (R2-2), under its buttons and its band.
pub const TILE_STRIP_FILL: Color32 = Color32::from_black_alpha(153);
/// The band's played part, 25 % white (premultiplied: `from_white_alpha` is no const fn), its head,
/// the pointer's line on it (80 % white).
pub const BAND_PLAYED: Color32 = Color32::from_rgba_premultiplied(64, 64, 64, 64);
pub const BAND_HEAD: Color32 = Color32::from_gray(255);
/// A chapter's mark on the band.
#[cfg(feature = "video")]
pub const BAND_MARK: Color32 = Color32::from_rgba_premultiplied(140, 140, 140, 140);
pub const BAND_POINTER: Color32 = Color32::from_rgba_premultiplied(204, 204, 204, 204);
/// A held button's fill and its icon (PRESS-B, R2-5), a lit button's fill.
pub const PRESS: Color32 = Color32::from_rgb(0xf0, 0xb4, 0x4c);
pub const PRESS_INK: Color32 = Color32::from_rgb(0x14, 0x14, 0x16);
/// The volume slider's track, 90 % black.
#[cfg(feature = "video")]
pub const SLIDER_TRACK: Color32 = Color32::from_black_alpha(230);
/// A controller's waiting ring: its track, 25 % white (the arc is `PRESS`).
#[cfg(feature = "video")]
pub const RING_TRACK: Color32 = Color32::from_rgba_premultiplied(64, 64, 64, 64);
/// A controller's answer plate (92 % black).
#[cfg(feature = "video")]
pub const ANSWER_PLATE: Color32 = Color32::from_black_alpha(235);

/// The crop's outside, dimmed.
pub const CROP_DIM: Color32 = Color32::from_black_alpha(140);
/// The frame's thirds (D-427): seen on a dark and on a bright picture, over neither.
pub const CROP_THIRDS: Color32 = Color32::from_rgba_premultiplied(90, 90, 90, 90);
/// The reorder mode's dim over each tile, under its big place number (T-365, D-359).
#[cfg(feature = "video")]
pub const REORDER_DIM: Color32 = Color32::from_black_alpha(150);
/// A video cell's play mark: its disc and its triangle (D-186).
pub const PLAY_DISC: Color32 = Color32::from_black_alpha(0xa0);
pub const PLAY_GLYPH: Color32 = Color32::from_gray(0xee);

// --- lines in amber that are not the status line's alert ---

/// The viewer's note under a picture: a damaged JPEG, its colour profile.
pub const NOTE: Color32 = Color32::from_rgb(255, 190, 60);
/// A plugin panel's error line in the `i` overlay (the histogram's, the swatches').
#[cfg(feature = "wasm")]
pub const PANEL_ERROR: Color32 = Color32::from_rgb(255, 190, 80);
/// A prompt's refusal under its field (the shrink dialog).
pub const PROMPT_ERROR: Color32 = Color32::from_rgb(255, 120, 90);

// --- cells that wait or failed ---

/// A grid cell whose thumbnail is still on its way: its gradient's top and bottom (T-444), the grid's
/// colour moved toward the text by 14 % and by 4 %.
pub fn thumb_waiting(p: &Palette) -> (Color32, Color32) {
    let of = |share| color(blik_core::config::blend(p.grid_background, p.text, share));
    (of(0.14), of(0.04))
}
/// A grid cell whose thumbnail failed: its fill and its cross.
pub const THUMB_FAILED: Color32 = Color32::from_rgb(0x3a, 0x22, 0x22);
pub const THUMB_FAILED_CROSS: Color32 = Color32::from_rgb(0xb0, 0x40, 0x40);
/// A collage cell still waiting for its picture or its video's still.
pub const COLLAGE_WAITING: Color32 = Color32::from_gray(30);
/// A collage cell's line ("...", "cannot decode").
pub const COLLAGE_LINE: Color32 = Color32::from_gray(160);
/// A clip screen's label ink (T-216).
#[cfg(feature = "video")]
pub const TILE_INK: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xe8);

// --- the tree's rows ---

/// A row's name, a recent folder that exists.
pub const TREE_ROW: Color32 = Color32::from_gray(220);
/// A folder's caret.
pub const TREE_CARET: Color32 = Color32::from_gray(150);
/// The row a drag would drop on.
pub const TREE_DROP: Color32 = Color32::from_rgb(0x28, 0x5a, 0x32);

// --- the first-run question's window sketches ---

pub const SKETCH_FRAME: Color32 = Color32::from_gray(150);
pub const SKETCH_MENU: Color32 = Color32::from_gray(52);
pub const SKETCH_TOOLS: Color32 = Color32::from_gray(76);
pub const SKETCH_INK: Color32 = Color32::from_gray(212);
pub const SKETCH_PICTURE: Color32 = Color32::from_rgb(78, 121, 178);
pub const SKETCH_HILL: Color32 = Color32::from_rgb(47, 79, 84);
pub const SKETCH_SUN: Color32 = Color32::from_rgb(236, 208, 134);

// --- data colours, the same in every theme ---

/// The checkerboard behind a transparent picture (D-083).
pub const CHECKER_DARK: Color32 = Color32::from_gray(0x66);
pub const CHECKER_LIGHT: Color32 = Color32::from_gray(0x99);
/// The histogram's channels (T-098).
#[cfg(feature = "wasm")]
pub const HIST_RED: Color32 = Color32::from_rgb(240, 90, 90);
#[cfg(feature = "wasm")]
pub const HIST_GREEN: Color32 = Color32::from_rgb(90, 220, 110);
#[cfg(feature = "wasm")]
pub const HIST_BLUE: Color32 = Color32::from_rgb(100, 150, 255);
/// A swatch's share on a light swatch and on a dark one (T-103).
#[cfg(feature = "wasm")]
pub const SWATCH_INK_DARK: Color32 = Color32::from_gray(20);
#[cfg(feature = "wasm")]
pub const SWATCH_INK_LIGHT: Color32 = Color32::from_gray(235);

/// A swatch's own colour.
#[cfg(feature = "wasm")]
pub fn swatch([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}

/// A picture fading out at alpha `a` (the collage's page turn).
pub fn fade(a: u8) -> Color32 {
    Color32::from_white_alpha(a)
}

// --- spacing, in steps of 4 px (the web KB's A5) ---

/// One step.
pub const STEP: f32 = 4.0;
/// A plate's or panel's padding (two steps).
pub const PAD: f32 = 2.0 * STEP;
/// The tiles window's bar (T-364, DESIGN 40.2): the strip's size across and its buttons' side (the
/// chrome's icon size in its frame).
#[cfg(feature = "video")]
pub const TILES_BAR: f32 = 9.0 * STEP;
#[cfg(feature = "video")]
pub const TILES_BAR_BUTTON: f32 = 7.0 * STEP;
/// A video tile's strip (T-479, R2-1): its height, each of its buttons' side and the band's height;
/// 28 later is this one line (D-403).
pub const TILE_STRIP: f32 = 6.0 * STEP;
/// The single view's strip as shipped (`[view] strip_height`, T-505): its height and its buttons' side.
pub const VIEW_STRIP: f32 = 8.0 * STEP;
/// The icons of a strip `side` high: a tile's 14, 9/16 of a higher one (18 at 32, 36 at 64).
pub fn strip_icon(side: f32) -> f32 {
    (side * 9.0 / 16.0).round().max(STRIP_ICON)
}
/// Its words: `BODY` up to the shipped height, then a point for every step (21 at 64).
pub fn strip_text(side: f32) -> f32 {
    BODY + ((side - VIEW_STRIP) / STEP).max(0.0)
}
/// The band's head, the line at the played point (T-473).
pub const BAND_HEAD_W: f32 = 2.0;
/// A chapter's mark on the band is this wide.
#[cfg(feature = "video")]
pub const BAND_MARK_W: f32 = 2.0;
/// The strip's icons (the canvas's 14 px in a 24 px button) and the slider's level (11 pt).
pub const STRIP_ICON: f32 = 14.0;
#[cfg(feature = "video")]
pub const SLIDER_TEXT: f32 = SMALL;
/// The band's times on a tile under `TILE_NARROW` (the canvas's 480); else `strip_text`, 13 on a tile.
pub const BAND_TIME_NARROW: f32 = 12.0;
/// Under this width a tile's strip sends back and forward to the more menu (R2-3).
pub const TILE_NARROW: f32 = 120.0 * STEP;
/// The volume slider (T-480, VOL-B): its track's width, its column's most height, and the room it
/// leaves for the tile's top row (the row's 28 pt and its 8 pt margins).
#[cfg(feature = "video")]
pub const SLIDER_W: f32 = 3.0 * STEP;
#[cfg(feature = "video")]
pub const SLIDER_MOST: f32 = 130.0;
#[cfg(feature = "video")]
pub const SLIDER_ROOM: f32 = 11.0 * STEP;
/// A controller's ring (T-481): its line's width and its gap outside the button.
#[cfg(feature = "video")]
pub const RING_W: f32 = 1.5;
#[cfg(feature = "video")]
pub const RING_GAP: f32 = 2.0;
/// A controller's answer plate's text (the canvas's 12 px).
#[cfg(feature = "video")]
pub const ANSWER_TEXT: f32 = 12.0;
/// A plate's distance from the window's edge.
pub const MARGIN: f32 = 10.0;

/// The most characters of a line that are laid out: no screen shows more, and a title in a video can have millions.
const LINE_MOST: usize = 1000;

/// `text` as one line, its end cut at `width`: what a file or a video says goes through here (T-566), for egui lays
/// the whole text out before it cuts.
pub fn one_line(
    text: &str,
    font: egui::FontId,
    ink: egui::Color32,
    width: f32,
) -> egui::text::LayoutJob {
    let end = text
        .char_indices()
        .nth(LINE_MOST)
        .map_or(text.len(), |c| c.0);
    let text = text.get(..end).unwrap_or(text).to_string();
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, ink);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    job
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    /// T-441: egui's widgets show the palette's states, and egui's own strokes keep their widths.
    #[test]
    fn egui_s_widgets_take_the_palette_s_states() {
        for (name, text_of) in blik_core::config::THEMES {
            let p = blik_core::config::parse_theme(text_of, name).unwrap();
            let s = p.states(p.panel_background);
            let mut style = egui::Style::default();
            let was = egui::Visuals::dark();
            style.visuals = was.clone();
            apply_visuals(&mut style, &p);
            let v = &style.visuals;
            assert_eq!(v.widgets.inactive.weak_bg_fill, color(s.rest), "{name}");
            assert_eq!(v.widgets.hovered.weak_bg_fill, color(s.hover), "{name}");
            assert_eq!(v.widgets.active.weak_bg_fill, color(s.pressed), "{name}");
            assert_eq!(v.selection.bg_fill, color(s.selected), "{name}");
            assert_eq!(
                v.widgets.noninteractive.bg_stroke.color,
                color(s.divider),
                "{name}"
            );
            for (a, b) in [
                (&v.widgets.inactive, &was.widgets.inactive),
                (&v.widgets.hovered, &was.widgets.hovered),
                (&v.widgets.active, &was.widgets.active),
            ] {
                assert_eq!(a.fg_stroke.color, text(&p), "{name}");
                assert_eq!(a.bg_stroke.width, b.bg_stroke.width, "{name}");
                assert_eq!(a.corner_radius, b.corner_radius, "{name}");
            }
        }
    }

    /// T-443: a dialog floats higher than a list (its shadow falls further and spreads wider), and each
    /// has a wide layer under a close one.
    #[test]
    fn a_dialog_s_shadow_is_deeper_than_a_list_s() {
        let (menu, dialog) = (Level::Menu.shadows(), Level::Dialog.shadows());
        for [wide, close] in [menu, dialog] {
            assert!(wide.blur > close.blur && wide.offset[1] > close.offset[1]);
        }
        for (m, d) in menu.iter().zip(&dialog) {
            assert!(d.blur > m.blur && d.offset[1] > m.offset[1]);
            assert!(d.color.a() > m.color.a());
        }
    }

    /// A call that types a colour or a font size: its opening up to its name's end; the scan then
    /// skips to the call's `(` (every `Color32`, `Rgba` and `Hsva` constructor, each `FontId` one).
    const TYPED: [&str; 5] = [
        "Color32::from_",
        "Rgba::from_",
        "Hsva::",
        "FontId::",
        ".size(",
    ];

    /// `src` with each test module's lines blanked, the numbering kept: a test builds colours to
    /// compare against. A module starts at its `#[cfg(...test...)]` line and ends at the `}` in
    /// column 0.
    fn without_tests(src: &str) -> String {
        let lines: Vec<&str> = src.lines().collect();
        let mut out = String::new();
        let mut inside = false;
        for (n, line) in lines.iter().enumerate() {
            // the item under the attribute, past any further attribute
            let next = lines[n + 1..]
                .iter()
                .find(|l| !l.starts_with("#["))
                .copied()
                .unwrap_or("");
            if line.starts_with("#[cfg(") && line.contains("test") && next.starts_with("mod ") {
                inside = true;
            }
            if !inside {
                out.push_str(line);
            }
            out.push('\n');
            if inside && *line == "}" {
                inside = false;
            }
        }
        out
    }

    /// Every `.rs` file under `dir`, its folders too (T-470: `video_tiles/` and `video/` were never
    /// read before).
    fn rust_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).expect("a source folder") {
            let p = e.expect("entry").path();
            if p.is_dir() {
                rust_files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }

    /// The places in `src` where a typed call takes a number as its first argument, as `line: text`.
    fn typed_numbers(src: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (n, line) in src.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for call in TYPED {
                let mut rest = code;
                while let Some(at) = rest.find(call) {
                    rest = rest.get(at + call.len()..).unwrap_or("");
                    // `.size(` holds its `(`; the others end before a constructor's name
                    let name_end = if call.ends_with('(') {
                        0
                    } else {
                        rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                            .unwrap_or(rest.len())
                    };
                    let after = rest.get(name_end..).unwrap_or("");
                    let after = if call.ends_with('(') {
                        format!("({after}")
                    } else {
                        after.to_string()
                    };
                    if let Some(args) = after.strip_prefix('(') {
                        if args.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
                            out.push(format!("{}: {}", n + 1, line.trim()));
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn the_scan_sees_a_typed_number() {
        assert_eq!(
            typed_numbers("let c = egui::Color32::from_gray(140);").len(),
            1
        );
        assert_eq!(typed_numbers("f(FontId::monospace( 13.0), x)").len(), 1);
        assert_eq!(typed_numbers("RichText::new(g).size(18.0)").len(), 1);
        assert!(typed_numbers("FontId::monospace(style::BODY)").is_empty());
        assert!(typed_numbers("Color32::from_rgb(r, g, b)").is_empty());
        assert!(typed_numbers("// Color32::from_gray(1) in a comment").is_empty());
        assert_eq!(
            typed_numbers("Color32::from_rgba_unmultiplied_const(1, 2, 3, 4)").len(),
            1
        );
        assert_eq!(typed_numbers("egui::FontId::new(13.0, family)").len(), 1);
        assert_eq!(typed_numbers("egui::Rgba::from_gray(0.4)").len(), 1);
        assert_eq!(typed_numbers("Hsva::new(0.4, 0.45, 0.42, 1.0)").len(), 1);
        let src = "fn a() {}\n#[cfg(all(test, unix))]\nmod tests {\n    Color32::from_gray(1);\n}\nColor32::from_gray(2);\n";
        assert_eq!(
            typed_numbers(&without_tests(src)),
            vec!["6: Color32::from_gray(2);"],
            "a test module's colours are left out, the lines after it are not"
        );
    }

    /// D-514: on Windows a program started without `os::tool` opens a black window. Here for this module's helpers.
    #[test]
    fn every_program_blik_asks_is_started_by_os_tool() {
        let blik = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut files = Vec::new();
        rust_files(&blik.join("src"), &mut files);
        rust_files(&blik.join("../blik-core/src"), &mut files);
        // `tool` itself, the user's own programs (one may want its terminal), and what only Linux has
        let may = ["os.rs", "open_with.rs", "tile_into.rs"];
        let mut found = Vec::new();
        for f in files {
            let name = f.file_name().unwrap_or_default().to_string_lossy();
            let text = std::fs::read_to_string(&f).expect("read");
            let starts = without_tests(&text).matches("Command::new(").count();
            assert!(
                starts > 0 || !may.contains(&&*name),
                "{name} starts nothing any more"
            );
            if starts > 0 && !may.contains(&&*name) {
                found.push(format!("{}: {starts}", f.display()));
            }
        }
        assert!(found.is_empty(), "not by os::tool:\n{}", found.join("\n"));
    }

    #[test]
    fn no_typed_style_outside_this_module() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        rust_files(&src, &mut files);
        files.sort();
        for folder in ["video", "video_tiles"] {
            assert!(
                files.iter().any(|f| f.starts_with(src.join(folder))),
                "no file of {folder}/ among the {} read",
                files.len()
            );
        }
        let mut found = Vec::new();
        for f in files {
            if f.file_name().is_some_and(|n| n == "style.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&f).expect("read");
            for hit in typed_numbers(&without_tests(&text)) {
                found.push(format!(
                    "{}:{hit}",
                    f.strip_prefix(&src).unwrap_or(&f).display()
                ));
            }
        }
        assert!(
            found.is_empty(),
            "a colour or size typed outside style.rs:\n{}",
            found.join("\n")
        );
    }
}
