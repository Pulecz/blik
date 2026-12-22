//! A picture's own strip (T-483, T-449, T-457; D-412, DESIGN 44.1): the bar a video tile has along its
//! bottom, with a picture's parts. In the single view it is 32 pt high and shows while the pointer moves
//! near the bottom; in a view tile 24 pt, with the tile's button row. Previous, the slideshow's pause and
//! next at its left, two places empty where a video has back and forward (so next stays under the pointer
//! when the list goes from a picture to a video), the band, the slideshow's seconds.
//!
//! The band is the list: filled up to the shown picture's place, a press or a drag goes to the place under
//! the pointer, and a plate over it shows that place's thumbnail, number and name.

use std::time::Instant;

#[cfg(feature = "video")]
use blik_core::input::Mode;
use blik_core::{Command, ItemId};
use eframe::egui;

use crate::glyph::{glyph_button, glyph_face, Look, SHOWN_FOR, WAKE_MOVE};
use crate::{chrome, fit, style, App, Host};

/// An area lower than this has no strip.
const LEAST: f32 = 15.0 * style::STEP;
/// The single view's strip shows while the pointer moves within this much of the bottom, or within the
/// bottom quarter of a higher window.
const ZONE: f32 = 24.0 * style::STEP;
/// The band's least width: under it previous and next leave the strip, then the seconds.
pub(crate) const BAND_LEAST: f32 = 20.0 * style::STEP;
/// The seconds' place, wide enough for "10.5 s".
const SECS_W: f32 = 12.0 * style::STEP;
/// The plate's picture at most, and the least height worth one.
const THUMB: egui::Vec2 = egui::vec2(48.0 * style::STEP, 32.0 * style::STEP);
const THUMB_LEAST: f32 = 12.0 * style::STEP;
/// The plate's words at most this wide: a long name is cut in its middle.
const WORDS_MOST: f32 = 72.0 * style::STEP;

/// The strip's buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Prev,
    Pause,
    Next,
}

impl Part {
    fn name(self) -> &'static str {
        match self {
            Part::Prev => "prev",
            Part::Pause => "pause",
            Part::Next => "next",
        }
    }

    fn command(self) -> Command {
        match self {
            Part::Prev => Command::Prev,
            Part::Pause => Command::ToggleSlideshow,
            Part::Next => Command::Next,
        }
    }

    /// The icon, the face without the icon font, the words, as on a tile's row.
    fn faces(self, playing: bool) -> (&'static str, &'static str, &'static str) {
        match self {
            Part::Prev => ("caret-left", "<", "previous"),
            Part::Pause if playing => ("pause", "stop", "stop the slideshow"),
            Part::Pause => ("play", "show", "start the slideshow"),
            Part::Next => ("caret-right", ">", "next"),
        }
    }
}

/// What the strip keeps between frames.
#[derive(Default)]
pub(crate) struct PictureStrip {
    /// Where the pointer's last move that counted ended, and when.
    moved: Option<(egui::Pos2, Instant)>,
    /// The strip as drawn in the last frame; None while it is hidden.
    pub(crate) rect: Option<egui::Rect>,
    /// The picture shown now has a strip, shown or hidden: a view tile's row leaves previous, pause and
    /// next to it.
    pub(crate) has: bool,
    /// A press that began on the strip is still down.
    held: bool,
    /// The plate's thumbnail as uploaded, with its tier.
    thumb: Option<(ItemId, u32, egui::TextureHandle)>,
    /// `--verbose`: the lines said last.
    said: Option<String>,
    said_plate: Option<String>,
}

/// Where the strip's parts lie.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layout {
    pub(crate) strip: egui::Rect,
    pub(crate) buttons: Vec<(Part, egui::Rect)>,
    pub(crate) band: egui::Rect,
    pub(crate) secs: Option<egui::Rect>,
}

/// The strip's parts along the bottom of `r`, `side` high. From `style::TILE_NARROW` up the buttons keep a
/// video's five places; under it they stand together; without room for the band previous and next go, then
/// the seconds.
pub(crate) fn layout(r: egui::Rect, side: f32) -> Layout {
    let strip = egui::Rect::from_min_max(egui::pos2(r.min.x, r.max.y - side), r.max);
    let wide = r.width() >= style::TILE_NARROW;
    let (parts, places): (&[(Part, usize)], usize) = if wide {
        (&[(Part::Prev, 0), (Part::Pause, 2), (Part::Next, 4)], 5)
    } else if prev_next_fit(r.width(), side) {
        (&[(Part::Prev, 0), (Part::Pause, 1), (Part::Next, 2)], 3)
    } else {
        (&[(Part::Pause, 0)], 1)
    };
    let left = r.min.x + side * places as f32;
    let secs = (r.max.x - SECS_W - left >= BAND_LEAST)
        .then(|| egui::Rect::from_min_max(egui::pos2(r.max.x - SECS_W, strip.min.y), strip.max));
    let right = secs.map_or(r.max.x, |s| s.min.x).max(left);
    Layout {
        strip,
        buttons: parts
            .iter()
            .map(|&(p, k)| {
                let at = egui::pos2(r.min.x + side * k as f32, strip.min.y);
                (p, egui::Rect::from_min_size(at, egui::vec2(side, side)))
            })
            .collect(),
        band: egui::Rect::from_min_max(
            egui::pos2(left, strip.min.y),
            egui::pos2(right, strip.max.y),
        ),
        secs,
    }
}

/// Whether a strip `width` wide has room for previous and next beside pause, the band and the seconds; when
/// not, a tile's more list has them.
pub(crate) fn prev_next_fit(width: f32, side: f32) -> bool {
    width - 3.0 * side - SECS_W >= BAND_LEAST
}

/// The picture whose place on the band is under `x`: each of the `len` has an equal part of it.
pub(crate) fn place_at(x: f32, band: egui::Rect, len: usize) -> usize {
    let f = if band.width() > 0.0 {
        f64::from((x - band.min.x) / band.width()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((f * len as f64) as usize).min(len.saturating_sub(1))
}

/// Where the band's fill ends for the picture at `cursor`: at its part's end, so the last one fills it.
pub(crate) fn filled_to(band: egui::Rect, cursor: usize, len: usize) -> f32 {
    let f = (cursor + 1) as f64 / len.max(1) as f64;
    band.min.x + (f64::from(band.width()) * f) as f32
}

/// The slideshow's seconds as the strip writes them: "4 s", "2.5 s".
pub(crate) fn secs_text(secs: f32) -> String {
    let s = format!("{secs:.1}");
    format!("{} s", s.strip_suffix(".0").unwrap_or(&s))
}

/// A rect as `--verbose` says it: physical pixels, `x,y,w,h`.
fn px(b: egui::Rect, ppp: f32) -> String {
    let v = [b.min.x, b.min.y, b.width(), b.height()].map(|x| (x * ppp).round().to_string());
    v.join(",")
}

impl App {
    /// The strip's height here: a tile's, or the single view's.
    pub(crate) fn picture_strip_side(&self) -> f32 {
        match self.host {
            Host::Window => style::VIEW_STRIP,
            Host::Tile(_) => style::TILE_STRIP,
        }
    }

    /// Whether this view shows a picture with a strip now, shown or hidden: a tile's row leaves it previous,
    /// pause and next.
    #[cfg(feature = "video")]
    pub(crate) fn has_picture_strip(&self) -> bool {
        self.pic_strip.has && self.mode == Mode::Viewer && self.video_shown().is_none()
    }

    /// Whether the picture this view shows has a strip, shown or hidden (`plain`: no compare, collage, crop,
    /// spread or tall strip, which have their own bottom or scroll).
    fn picture_has_strip(&self, rect: egui::Rect, plain: bool) -> bool {
        self.picture_strip_on && plain && self.playlist.len() > 1 && rect.height() >= LEAST
    }

    /// The strip's parts this frame in the picture's area `rect`, or None while it is hidden: shown for
    /// `SHOWN_FOR` after a move (in the single view one near the bottom), while the pointer rests on it once
    /// shown, and while a press on it is held.
    pub(crate) fn picture_strip_layout(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
        plain: bool,
    ) -> Option<Layout> {
        self.pic_strip.has = self.picture_has_strip(rect, plain);
        let icons = self.load_icons(ctx);
        // laid out once the icon font is live, never with word faces first (T-478)
        let ready = self.pic_strip.has && (icons || !cfg!(feature = "chrome-icons"));
        let at = layout(rect, self.picture_strip_side());
        let zone = match self.host {
            Host::Window => {
                rect.with_min_y(rect.max.y - (rect.height() / 4.0).max(ZONE).min(rect.height()))
            }
            Host::Tile(_) => rect,
        };
        let (hover, down, came) = ctx.input(|i| {
            let came = i
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::PointerMoved(_)));
            (i.pointer.hover_pos(), i.pointer.any_down(), came)
        });
        let s = &mut self.pic_strip;
        let p = hover.filter(|p| ready && zone.contains(*p));
        if let Some(p) = p.filter(|_| came && !down) {
            if s.moved.is_none_or(|(q, _)| q.distance(p) >= WAKE_MOVE) {
                s.moved = Some((p, Instant::now()));
            }
        }
        if p.is_none() {
            s.moved = None;
        }
        let was = s.rect.is_some();
        let on = was && p.is_some_and(|p| at.strip.contains(p));
        let left = s.moved.map_or(std::time::Duration::ZERO, |(_, t)| {
            SHOWN_FOR.saturating_sub(t.elapsed())
        });
        s.held &= down && ready;
        if !(s.held || on || !left.is_zero()) {
            s.rect = None;
            s.thumb = None;
            s.said_plate = None;
            if s.said.take().is_some() && self.verbose {
                println!("blik: picture strip hidden");
            }
            return None;
        }
        if !on && !s.held {
            ctx.request_repaint_after(left);
        }
        s.rect = Some(at.strip);
        Some(at)
    }

    /// Draw the strip over the picture and take its presses: they reach no picture, and the wheel on it
    /// zooms nothing.
    pub(crate) fn picture_strip(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        area: egui::Rect,
        at: &Layout,
    ) {
        let side = self.picture_strip_side();
        let icon = if side > style::TILE_STRIP {
            style::VIEW_STRIP_ICON
        } else {
            style::STRIP_ICON
        };
        let icons = self.load_icons(ctx);
        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        painter.rect_filled(at.strip, 0.0, style::TILE_STRIP_FILL);
        let salt = self.ui_id("picture_strip");
        // under the parts: an empty place is the strip's too
        let whole = ui.interact(at.strip, salt, egui::Sense::click_and_drag());
        let look = Look {
            rest: None,
            bar: true,
            lit: false,
            off: false,
            ink: None,
        };
        let mut run = None;
        let mut near = None;
        let (cursor, len) = (self.playlist.cursor(), self.playlist.len());
        for &(part, rect) in &at.buttons {
            let (name, short, words) = part.faces(self.slideshow);
            let face = chrome::face(name, short, icons, icon);
            // with the neighbour's plate up, the words would be a second box beside it
            let to = match part {
                Part::Prev => cursor.checked_sub(1),
                Part::Next => Some(cursor + 1).filter(|n| *n < len),
                Part::Pause => None,
            }
            .filter(|_| self.strip_neighbour_preview);
            let draw = if to.is_some() {
                glyph_face
            } else {
                glyph_button
            };
            let resp = draw(ui, rect, salt.with(part.name()), face, words, look);
            if resp.clicked() {
                run = Some(part.command());
            }
            if resp.hovered() {
                near = to.map(|n| (n, rect.center().x));
            }
        }
        // the seconds: a click is pause's, the wheel a step each
        if let Some(r) = at.secs {
            let resp = ui
                .interact(r, salt.with("secs"), egui::Sense::click())
                .on_hover_text(
                    "seconds a picture: the wheel changes them, a click starts or stops",
                );
            if resp.hovered() {
                painter.rect_filled(r, 0.0, style::BAND_PLAYED);
                for up in wheel_steps(ctx) {
                    let cmd = if up {
                        Command::SlideshowSlower
                    } else {
                        Command::SlideshowFaster
                    };
                    self.execute(cmd, ctx);
                }
            }
            if resp.clicked() {
                run = Some(Command::ToggleSlideshow);
            }
            painter.text(
                r.center(),
                egui::Align2::CENTER_CENTER,
                secs_text(self.slideshow_secs),
                style::prop(style::BODY),
                style::OSD_TEXT,
            );
        }
        // the band: a press or a drag goes to the place under the pointer, once a picture
        let band = ui.interact(at.band, salt.with("band"), egui::Sense::click_and_drag());
        self.pic_strip.held = whole.is_pointer_button_down_on() || band.is_pointer_button_down_on();
        if band.is_pointer_button_down_on() {
            if let Some(p) = band.interact_pointer_pos() {
                let to = place_at(p.x, at.band, len);
                if to != cursor {
                    if self.verbose {
                        println!("blik: picture strip goes to {} of {len}", to + 1);
                    }
                    self.go(to);
                }
            }
        }
        self.draw_place_band(&painter, at.band);
        let hover = ctx.input(|i| i.pointer.hover_pos());
        if let Some(p) = hover.filter(|p| at.band.contains(*p) || band.is_pointer_button_down_on())
        {
            let x = p.x.clamp(at.band.min.x, at.band.max.x);
            let pointer = egui::Stroke::new(1.0, style::BAND_POINTER);
            painter.vline(x, at.band.y_range(), pointer);
            near = Some((place_at(x, at.band, len), x));
        }
        match near {
            Some((n, x)) => self.place_plate(ctx, &painter, area, at.strip.min.y, n, x),
            None => self.pic_strip.said_plate = None,
        }
        if self.verbose {
            let ppp = ctx.pixels_per_point();
            let mut line = format!("blik: picture strip at {}", px(at.strip, ppp));
            for (p, r) in &at.buttons {
                line += &format!("; {} at {}", p.name(), px(*r, ppp));
            }
            line += &format!("; band at {}", px(at.band, ppp));
            if let Some(r) = at.secs {
                line += &format!("; secs at {}", px(r, ppp));
            }
            if self.pic_strip.said.as_ref() != Some(&line) {
                println!("{line}");
                self.pic_strip.said = Some(line);
            }
        }
        if let Some(cmd) = run {
            if self.verbose {
                println!("blik: picture strip runs {}", cmd.name());
            }
            self.execute(cmd, ctx);
        }
    }

    /// The band's fill up to the shown picture's place, its number at the left and its name at the right.
    fn draw_place_band(&self, painter: &egui::Painter, band: egui::Rect) {
        let (cursor, len) = (self.playlist.cursor(), self.playlist.len());
        let head = filled_to(band, cursor, len);
        painter.rect_filled(band.with_max_x(head), 0.0, style::BAND_PLAYED);
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2((head - style::BAND_HEAD_W).max(band.min.x), band.min.y),
                egui::pos2(head, band.max.y),
            ),
            0.0,
            style::BAND_HEAD,
        );
        let ink = style::OSD_TEXT;
        let font = style::prop(if band.width() < style::TILE_NARROW / 2.0 {
            style::BAND_TIME_NARROW
        } else {
            style::BAND_TIME
        });
        let place = format!("{} / {len}", cursor + 1);
        let place = painter.layout_no_wrap(place, font.clone(), ink);
        let y = band.center().y - place.size().y / 2.0;
        let room = band.width() - place.size().x - 4.0 * style::PAD;
        if room < 0.0 {
            return; // the fill alone says where
        }
        painter.galley(egui::pos2(band.min.x + style::PAD, y), place, ink);
        let Some(it) = self.playlist.current().filter(|_| room >= BAND_LEAST) else {
            return;
        };
        let width = |s: &str| {
            painter
                .layout_no_wrap(s.to_string(), font.clone(), ink)
                .size()
                .x
        };
        let name = fit::fit_middle(&it.source.label(), room, &width);
        let name = painter.layout_no_wrap(name, font.clone(), ink);
        let x = band.max.x - style::PAD - name.size().x;
        painter.galley(egui::pos2(x, y), name, ink);
    }

    /// The plate over the strip for the picture at `n`, its middle at `x`: the thumbnail over the number and
    /// the name. The plate has its full size at once, so it stands still while the pointer runs along the
    /// band; the thumbnail comes when it is read.
    fn place_plate(
        &mut self,
        ctx: &egui::Context,
        painter: &egui::Painter,
        area: egui::Rect,
        bottom: f32,
        n: usize,
        x: f32,
    ) {
        let Some((id, source)) = self
            .playlist
            .items()
            .get(n)
            .map(|it| (it.id, it.source.clone()))
        else {
            return;
        };
        let pad = style::PAD;
        let font = style::prop(style::BODY);
        let ink = style::OSD_TEXT;
        let words = format!("{} / {}  {}", n + 1, self.playlist.len(), source.label());
        let width = |s: &str| {
            painter
                .layout_no_wrap(s.to_string(), font.clone(), ink)
                .size()
                .x
        };
        let most = WORDS_MOST.min(area.width() - 2.0 * pad);
        let words =
            painter.layout_no_wrap(fit::fit_middle(&words, most, &width), font.clone(), ink);
        // the picture gets what the area leaves over the words
        let free = bottom - area.min.y - words.size().y - 4.0 * pad;
        let high = free.min(THUMB.y);
        let thumb = (high >= THUMB_LEAST && THUMB.x + 2.0 * pad <= area.width())
            .then(|| egui::vec2(THUMB.x, high));
        let size = egui::vec2(
            words.size().x.max(thumb.map_or(0.0, |t| t.x)) + 2.0 * pad,
            words.size().y + thumb.map_or(0.0, |t| t.y + pad) + 2.0 * pad,
        );
        let left = (x - size.x / 2.0).clamp(area.min.x, (area.max.x - size.x).max(area.min.x));
        let plate =
            egui::Rect::from_min_size(egui::pos2(left, bottom - size.y - style::STEP), size);
        painter.rect_filled(plate, 3.0, style::OSD_PLATE);
        let words_at = egui::pos2(
            plate.center().x - words.size().x / 2.0,
            plate.max.y - pad - words.size().y,
        );
        painter.galley(words_at, words, ink);
        let mut shown = "words only".to_string();
        if let Some(room) = thumb {
            let slot = egui::Rect::from_min_size(
                egui::pos2(plate.center().x - room.x / 2.0, plate.min.y + pad),
                room,
            );
            shown = "no thumbnail yet".to_string();
            let ppp = ctx.pixels_per_point();
            let tier = blik_core::thumbs::tier_for(THUMB.x * ppp);
            if self.pic_strip.thumb.as_ref().map(|(i, t, _)| (*i, *t)) != Some((id, tier)) {
                match self.thumbs.get(id, tier) {
                    Some(img) => {
                        let color = egui::ColorImage::from_rgba_unmultiplied(
                            [img.width as usize, img.height as usize],
                            &img.rgba,
                        );
                        let tex =
                            ctx.load_texture("strip-thumb", color, egui::TextureOptions::LINEAR);
                        self.pic_strip.thumb = Some((id, tier, tex));
                    }
                    None => self.thumbs.set_want(vec![(id, source)], tier),
                }
            }
            let have = self.pic_strip.thumb.as_ref().filter(|(i, _, _)| *i == id);
            if let Some((_, _, tex)) = have {
                let full = tex.resolution_vec2() / ppp;
                let k = (room.x / full.x).min(room.y / full.y).min(1.0);
                let r = egui::Rect::from_center_size(slot.center(), full * k);
                let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(tex.id(), r, uv, egui::Color32::WHITE);
                shown = format!("thumbnail at {}", px(r, ppp));
            } else if self.thumbs.error(id).is_some() {
                let muted = style::PROGRESS_MUTED;
                let middle = egui::Align2::CENTER_CENTER;
                painter.text(slot.center(), middle, "cannot open", font, muted);
                shown = "cannot open".to_string();
            }
        }
        if self.verbose {
            let line = format!("blik: picture strip plate {}, {shown}", n + 1);
            if self.pic_strip.said_plate.as_ref() != Some(&line) {
                println!("{line}");
                self.pic_strip.said_plate = Some(line);
            }
        }
    }
}

/// This frame's wheel detents, up or down each.
fn wheel_steps(ctx: &egui::Context) -> Vec<bool> {
    ctx.input(|i| {
        let steps = i.events.iter().filter_map(|e| match e {
            egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => Some(delta.y > 0.0),
            _ => None,
        });
        steps.collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(w, h))
    }

    #[test]
    fn next_keeps_a_videos_place_and_the_parts_fill_the_strip() {
        for side in [style::TILE_STRIP, style::VIEW_STRIP] {
            let at = layout(area(1280.0, 720.0), side);
            assert_eq!(at.strip.height(), side);
            let x: Vec<(Part, f32)> = at.buttons.iter().map(|(p, r)| (*p, r.min.x)).collect();
            assert_eq!(
                x,
                [
                    (Part::Prev, 100.0),
                    (Part::Pause, 100.0 + 2.0 * side),
                    (Part::Next, 100.0 + 4.0 * side)
                ]
            );
            assert_eq!(at.band.min.x, 100.0 + 5.0 * side);
            let secs = at.secs.unwrap();
            assert_eq!((at.band.max.x, secs.max.x), (secs.min.x, 1380.0));
        }
    }

    #[test]
    fn a_narrow_tile_gives_up_places_before_its_band() {
        let side = style::TILE_STRIP;
        let parts = |w: f32| {
            let at = layout(area(w, 200.0), side);
            let names: Vec<Part> = at.buttons.iter().map(|(p, _)| *p).collect();
            assert!(at.secs.is_none() || at.band.width() >= BAND_LEAST, "{w}");
            (names, at.secs.is_some())
        };
        let all = vec![Part::Prev, Part::Pause, Part::Next];
        assert_eq!(parts(479.0), (all.clone(), true));
        assert_eq!(
            layout(area(479.0, 200.0), side).band.min.x,
            100.0 + 3.0 * side
        );
        assert_eq!(parts(200.0), (all, true));
        assert_eq!(parts(199.0), (vec![Part::Pause], true));
        assert_eq!(parts(151.0), (vec![Part::Pause], false));
        assert!(prev_next_fit(200.0, side) && !prev_next_fit(199.0, side));
    }

    #[test]
    fn the_band_goes_to_the_place_under_the_pointer() {
        let band = area(340.0, 32.0);
        assert_eq!(place_at(100.0, band, 340), 0);
        assert_eq!(place_at(217.5, band, 340), 117);
        assert_eq!(place_at(440.0, band, 340), 339);
        assert_eq!(place_at(-5.0, band, 340), 0);
        assert_eq!(place_at(9000.0, band, 340), 339);
        assert_eq!(place_at(200.0, band, 0), 0);
        // a press leaves the fill's end at most one place right of the pointer
        for len in [2, 7, 340, 20_000] {
            for x in [100.0, 133.3, 271.0, 439.9] {
                let i = place_at(x, band, len);
                let end = filled_to(band, i, len);
                assert!(
                    end >= x - 0.1 && end <= x + 340.0 / len as f32 + 0.1,
                    "{len} {x} {end}"
                );
            }
            assert_eq!(filled_to(band, len - 1, len), 440.0);
        }
    }

    #[test]
    fn seconds_are_written_short() {
        assert_eq!(secs_text(4.0), "4 s");
        assert_eq!(secs_text(2.5), "2.5 s");
        assert_eq!(secs_text(10.5), "10.5 s");
        assert_eq!(secs_text(0.1), "0.1 s");
    }
}
