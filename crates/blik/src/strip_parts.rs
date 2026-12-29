//! What the strips along the bottom share: a video tile's (DESIGN 40.10), a picture's (44.1) and a single
//! video's (44.4). When one shows, the band with its times, the plate over it, the sound's slider.

use std::time::{Duration, Instant};

use eframe::egui;

use crate::glyph::{SHOWN_FOR, WAKE_MOVE};
use crate::style;

/// The single view's strip shows while the pointer moves within this much of the bottom, or within the
/// bottom quarter of a higher window.
const ZONE: f32 = 24.0 * style::STEP;

/// A rect as `--verbose` says it: physical pixels, `x,y,w,h`.
pub(crate) fn px(b: egui::Rect, ppp: f32) -> String {
    let v = [b.min.x, b.min.y, b.width(), b.height()].map(|x| (x * ppp).round().to_string());
    v.join(",")
}

/// This frame's wheel steps, up as true; `who` asks.
pub(crate) fn wheel_steps(ctx: &egui::Context, who: &'static str) -> Vec<bool> {
    let turned = |e: &egui::Event| match e {
        egui::Event::MouseWheel { unit, delta, .. } if delta.y != 0.0 => Some((*unit, delta.y)),
        _ => None,
    };
    let turns: Vec<_> = ctx.input(|i| i.events.iter().filter_map(turned).collect());
    let steps = turns
        .into_iter()
        .flat_map(|(unit, y)| wheel_step(ctx, who, unit, y));
    steps.collect()
}

/// The steps of one wheel event: one. But a Mac's trackpad sends its way in many small parts, which are summed for `who`.
pub(crate) fn wheel_step(
    ctx: &egui::Context,
    who: &'static str,
    unit: egui::MouseWheelUnit,
    y: f32,
) -> impl Iterator<Item = bool> {
    let steps = if cfg!(target_os = "macos") && unit == egui::MouseWheelUnit::Point {
        let rest = egui::Id::unique("wheel way").with(who);
        ctx.data_mut(|d| whole_steps(d.get_temp_mut_or_default(rest), y))
    } else {
        1
    };
    std::iter::repeat_n(y > 0.0, steps)
}

/// Adds `y` points to the way so far and takes the whole steps out of it. Turning round starts anew.
fn whole_steps(way: &mut f32, y: f32) -> usize {
    const POINTS_PER_STEP: f32 = 50.0;
    if *way * y < 0.0 {
        *way = 0.0;
    }
    *way += y;
    let steps = (*way / POINTS_PER_STEP).trunc();
    *way -= steps * POINTS_PER_STEP;
    steps.abs() as usize
}

/// The plate's picture at its largest, and the lowest one worth drawing.
pub(crate) const THUMB: egui::Vec2 = egui::vec2(48.0 * style::STEP, 32.0 * style::STEP);
const THUMB_LEAST: f32 = 12.0 * style::STEP;

/// The plate over a strip, its middle at `x`, its lower edge over `bottom`: `words` under the place of a
/// picture as large as `most`, or words alone where `area` has no room for one. Returns that place. The
/// plate has its full size at once, so it stands still while the picture is on its way.
pub(crate) fn draw_place_plate(
    painter: &egui::Painter,
    area: egui::Rect,
    bottom: f32,
    x: f32,
    words: std::sync::Arc<egui::Galley>,
    most: egui::Vec2,
) -> Option<egui::Rect> {
    let pad = style::PAD;
    // the picture gets what the area leaves over the words
    let free = bottom - area.min.y - words.size().y - 4.0 * pad;
    let high = free.min(most.y);
    let thumb = (high >= THUMB_LEAST && most.x + 2.0 * pad <= area.width())
        .then(|| egui::vec2(most.x, high));
    let size = egui::vec2(
        words.size().x.max(thumb.map_or(0.0, |t| t.x)) + 2.0 * pad,
        words.size().y + thumb.map_or(0.0, |t| t.y + pad) + 2.0 * pad,
    );
    let left = (x - size.x / 2.0).clamp(area.min.x, (area.max.x - size.x).max(area.min.x));
    let plate = egui::Rect::from_min_size(egui::pos2(left, bottom - size.y - style::STEP), size);
    painter.rect_filled(plate, 3.0, style::OSD_PLATE);
    let words_at = egui::pos2(
        plate.center().x - words.size().x / 2.0,
        plate.max.y - pad - words.size().y,
    );
    painter.galley(words_at, words, style::OSD_TEXT);
    thumb.map(|room| {
        egui::Rect::from_min_size(
            egui::pos2(plate.center().x - room.x / 2.0, plate.min.y + pad),
            room,
        )
    })
}

/// `tex` in the middle of `slot`, as large as fits and never enlarged; where it was drawn.
pub(crate) fn draw_fitted(
    painter: &egui::Painter,
    slot: egui::Rect,
    tex: &egui::TextureHandle,
    ppp: f32,
) -> egui::Rect {
    let full = tex.resolution_vec2() / ppp;
    let k = (slot.width() / full.x).min(slot.height() / full.y).min(1.0);
    let r = egui::Rect::from_center_size(slot.center(), full * k);
    let uv = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    painter.image(tex.id(), r, uv, egui::Color32::WHITE);
    r
}

/// The lowest area with a strip `side` high: 60 pt for the shipped heights, half as much again as a higher one.
pub(crate) fn least(side: f32) -> f32 {
    (15.0 * style::STEP).max(1.5 * side)
}

/// Where a pointer's move wakes the strip of the view in `rect`: near the bottom of a window (`window`), all
/// over a tile.
pub(crate) fn wake_zone(rect: egui::Rect, window: bool) -> egui::Rect {
    if window {
        rect.with_min_y(rect.max.y - (rect.height() / 4.0).max(ZONE).min(rect.height()))
    } else {
        rect
    }
}

/// When a view's strip shows.
#[derive(Default)]
pub(crate) struct Wake {
    /// Where the pointer's last move that counted ended, and when.
    moved: Option<(egui::Pos2, Instant)>,
    /// When a key did something the strip shows.
    nudged: Option<Instant>,
    up: bool,
}

impl Wake {
    /// Show the strip for `SHOWN_FOR` from `at` on, wherever the pointer is.
    #[cfg(feature = "video")]
    pub(crate) fn nudge(&mut self, at: Instant) {
        self.nudged = self.nudged.max(Some(at));
    }

    /// Whether the strip shows this frame: for `SHOWN_FOR` after a move in `zone`, while the pointer rests
    /// `on` it once shown, and while a press on it is `held`. No `zone`: it cannot show now.
    pub(crate) fn step(
        &mut self,
        ctx: &egui::Context,
        zone: Option<egui::Rect>,
        on: impl Fn(egui::Pos2) -> bool,
        held: bool,
    ) -> bool {
        let Some(zone) = zone else {
            *self = Wake::default();
            return false;
        };
        let (hover, down, came) = ctx.input(|i| {
            let came = i
                .events
                .iter()
                .any(|e| matches!(e, egui::Event::PointerMoved(_)));
            (i.pointer.hover_pos(), i.pointer.any_down(), came)
        });
        match hover.filter(|p| zone.contains(*p)) {
            Some(p) => {
                let far = self.moved.is_none_or(|(q, _)| q.distance(p) >= WAKE_MOVE);
                if came && !down && far {
                    self.moved = Some((p, Instant::now()));
                }
            }
            None => self.moved = None,
        }
        let on = self.up && hover.is_some_and(on);
        let last = self.moved.map(|(_, t)| t).max(self.nudged);
        let left = last.map_or(Duration::ZERO, |t| SHOWN_FOR.saturating_sub(t.elapsed()));
        self.up = held || on || !left.is_zero();
        if self.up && !on && !held {
            ctx.request_repaint_after(left);
        }
        self.up
    }
}

#[cfg(feature = "video")]
pub(crate) use video::*;

#[cfg(feature = "video")]
mod video {
    use super::*;
    use blik_core::units;

    /// The plate's space around its text.
    const PLATE_PAD: egui::Vec2 = egui::vec2(6.0, 3.0);
    /// The slider's column under this height is not raised (the wheel on the sound icon still steps).
    const COLUMN_LEAST: f32 = 12.0 * style::STEP;
    /// The column's room above its track for the level, and below it.
    const COLUMN_TOP: f32 = 5.0 * style::STEP;
    pub(crate) const COLUMN_BOTTOM: f32 = 2.0 * style::STEP;
    /// A wheel step on the sound, in mpv's volume points.
    const VOLUME_STEP: f64 = 5.0;
    /// The slider's full mark, mpv's 100; a louder core (its `volume-max` is 130) fills it.
    const VOLUME_FULL: f64 = 100.0;

    /// The slider's column standing on the strip over the sound icon `sound`, in a view whose top is `top`;
    /// None where it would be too low. It stops under the top row's place.
    pub(crate) fn column(sound: egui::Rect, top: f32) -> Option<egui::Rect> {
        let high = (sound.min.y - top - style::SLIDER_ROOM).min(style::SLIDER_MOST);
        (high >= COLUMN_LEAST).then(|| {
            egui::Rect::from_min_max(
                egui::pos2(sound.min.x, sound.min.y - high),
                egui::pos2(sound.max.x, sound.min.y),
            )
        })
    }

    /// The slider's track in its column: `style::SLIDER_W` wide in its middle, below the level.
    pub(crate) fn track(column: egui::Rect) -> egui::Rect {
        let (x, half) = (column.center().x, style::SLIDER_W / 2.0);
        egui::Rect::from_min_max(
            egui::pos2(x - half, column.min.y + COLUMN_TOP),
            egui::pos2(x + half, column.max.y - COLUMN_BOTTOM),
        )
    }

    /// The time at x in the band `band` of a video `duration` seconds long, inside 0 ..= duration.
    pub(crate) fn time_at(x: f32, band: egui::Rect, duration: f64) -> f64 {
        let f = if band.width() > 0.0 {
            ((x - band.min.x) / band.width()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        f64::from(f) * duration.max(0.0)
    }

    /// The volume at y on the slider's track `track`, 0 at its bottom ..= `VOLUME_FULL` at its top,
    /// whole points.
    pub(crate) fn volume_at(y: f32, track: egui::Rect) -> f64 {
        let f = if track.height() > 0.0 {
            ((track.max.y - y) / track.height()).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (f64::from(f) * VOLUME_FULL).round()
    }

    /// The volume after a wheel step from `v`: up stops at the full mark, unless the core is already
    /// louder (then it stays where it is), down at 0.
    pub(crate) fn volume_stepped(v: f64, up: bool) -> f64 {
        if up {
            (v + VOLUME_STEP).min(v.max(VOLUME_FULL))
        } else {
            (v - VOLUME_STEP).max(0.0)
        }
    }

    /// The band's times: the elapsed at its left, the remaining at its right ("-00:16"), as mpv's OSD
    /// writes a time.
    pub(crate) fn band_times(at: f64, duration: f64) -> (String, String) {
        let at = at.clamp(0.0, duration.max(0.0));
        (
            units::clock(at),
            format!("-{}", units::clock(duration.max(0.0) - at)),
        )
    }

    /// The slider's level over its track: the volume, "?" before the core says it, "muted" when muted.
    pub(crate) fn level_label(volume: Option<f64>, muted: bool) -> String {
        if muted {
            return "muted".to_string();
        }
        volume.map_or_else(|| "?".to_string(), |v| format!("{v:.0}"))
    }

    /// The band: the played part, a mark at each of `marks` (seconds), the played point's head, the times at
    /// its ends (`narrow`: smaller).
    pub(crate) fn draw_band(
        painter: &egui::Painter,
        band: egui::Rect,
        pos: Option<f64>,
        duration: Option<f64>,
        marks: &[f64],
        narrow: bool,
    ) {
        let x_of = |t: f64, d: f64| band.min.x + band.width() * ((t / d) as f32).clamp(0.0, 1.0);
        let head_x = match (pos, duration) {
            (Some(p), Some(d)) => x_of(p, d),
            _ => band.min.x,
        };
        painter.rect_filled(band.with_max_x(head_x), 0.0, style::BAND_PLAYED);
        let bar = |x: f32, w: f32, fill: egui::Color32| {
            let at = egui::pos2(x, band.center().y);
            let r = egui::Rect::from_center_size(at, egui::vec2(w, band.height()));
            painter.rect_filled(r, 0.0, fill);
        };
        if let Some(d) = duration {
            for t in marks {
                bar(x_of(*t, d), style::BAND_MARK_W, style::BAND_MARK);
            }
        }
        bar(head_x, style::BAND_HEAD_W, style::BAND_HEAD);
        let (Some(p), Some(d)) = (pos, duration) else {
            return;
        };
        let size = if narrow {
            style::BAND_TIME_NARROW
        } else {
            style::strip_text(band.height())
        };
        let (gone, left) = band_times(p, d);
        let font = style::prop(size);
        let gone = painter.layout_no_wrap(gone, font.clone(), style::OSD_TEXT);
        let left = painter.layout_no_wrap(left, font, style::OSD_TEXT);
        // both or neither: a band too short for them keeps its fill alone
        if gone.size().x + left.size().x + 4.0 * style::PAD > band.width() {
            return;
        }
        let y = band.center().y - gone.size().y / 2.0;
        let at = egui::pos2(band.min.x + style::PAD, y);
        painter.galley(at, gone, style::OSD_TEXT);
        let x = band.max.x - style::PAD - left.size().x;
        painter.galley(egui::pos2(x, y), left, style::OSD_TEXT);
    }

    /// The pointer on the band at x: a line there, and `text` on a plate above it inside `area`.
    pub(crate) fn draw_time_plate(
        painter: &egui::Painter,
        area: egui::Rect,
        band: egui::Rect,
        x: f32,
        text: String,
    ) {
        let line = egui::Stroke::new(1.0, style::BAND_POINTER);
        painter.vline(x, band.y_range(), line);
        let galley = painter.layout_no_wrap(text, style::prop(style::BODY), style::OSD_TEXT);
        let size = galley.size() + 2.0 * PLATE_PAD;
        let left = (x - size.x / 2.0).clamp(area.min.x, (area.max.x - size.x).max(area.min.x));
        let at = egui::pos2(left, band.min.y - size.y - style::STEP);
        let plate = egui::Rect::from_min_size(at, size);
        painter.rect_filled(plate, 3.0, style::OSD_PLATE);
        painter.galley(plate.min + PLATE_PAD, galley, style::OSD_TEXT);
    }

    /// The slider: the column, its level on top, its track filled from the bottom.
    pub(crate) fn draw_slider(
        painter: &egui::Painter,
        column: egui::Rect,
        volume: Option<f64>,
        muted: bool,
    ) {
        let round = egui::CornerRadius {
            nw: 6,
            ne: 6,
            sw: 0,
            se: 0,
        };
        painter.rect_filled(column, round, style::TILE_STRIP_FILL);
        let level = painter.layout_no_wrap(
            level_label(volume, muted),
            style::prop(style::SLIDER_TEXT),
            style::OSD_TEXT,
        );
        let top = egui::pos2(
            column.center().x - level.size().x / 2.0,
            column.min.y + (COLUMN_TOP - level.size().y) / 2.0,
        );
        painter.galley(top, level, style::OSD_TEXT);
        let tr = track(column);
        let radius = style::SLIDER_W / 2.0;
        painter.rect_filled(tr, radius, style::SLIDER_TRACK);
        let heard = volume.map_or(0.0, |x| (x / VOLUME_FULL).clamp(0.0, 1.0) as f32);
        let fill = if muted {
            style::PROGRESS_MUTED
        } else {
            style::BAND_HEAD
        };
        let filled = tr.with_min_y(tr.max.y - tr.height() * heard);
        painter.rect_filled(filled, radius, fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    #[test]
    fn a_window_wakes_its_strip_near_the_bottom_and_a_tile_anywhere() {
        let r = rect(0.0, 0.0, 1280.0, 720.0);
        assert_eq!(wake_zone(r, true), rect(0.0, 540.0, 1280.0, 180.0));
        assert_eq!(wake_zone(r, false), r);
        // a low window: 96 pt, or all of one lower still
        let low = rect(0.0, 10.0, 640.0, 200.0);
        assert_eq!(wake_zone(low, true), rect(0.0, 114.0, 640.0, 96.0));
        let least = rect(0.0, 10.0, 640.0, 80.0);
        assert_eq!(wake_zone(least, true), least);
    }

    #[cfg(feature = "video")]
    #[test]
    fn x_on_the_band_is_the_time_there_inside_the_video() {
        let band = rect(100.0, 0.0, 200.0, style::TILE_STRIP);
        assert_eq!(time_at(100.0, band, 60.0), 0.0);
        assert_eq!(time_at(200.0, band, 60.0), 30.0);
        assert_eq!(time_at(300.0, band, 60.0), 60.0);
        // a drag past either end holds at that end
        assert_eq!(time_at(20.0, band, 60.0), 0.0);
        assert_eq!(time_at(900.0, band, 60.0), 60.0);
        // a band with no width, a video of no length
        assert_eq!(time_at(5.0, rect(5.0, 0.0, 0.0, 1.0), 60.0), 0.0);
        assert_eq!(time_at(200.0, band, -1.0), 0.0);
    }

    #[cfg(feature = "video")]
    #[test]
    fn the_band_says_the_elapsed_and_the_remaining_as_mpv_does() {
        assert_eq!(band_times(14.2, 30.0), ("00:14".into(), "-00:15".into()));
        assert_eq!(
            band_times(3723.0, 7200.0),
            ("1:02:03".into(), "-57:57".into())
        );
        // a position past the end (a stale time-pos) holds at the end
        assert_eq!(band_times(40.0, 30.0), ("00:30".into(), "-00:00".into()));
        assert_eq!(level_label(Some(70.4), false), "70");
        assert_eq!(level_label(Some(70.0), true), "muted");
        assert_eq!(level_label(None, false), "?");
    }

    #[test]
    fn a_swipe_of_small_parts_is_a_few_steps() {
        let mut way = 0.0;
        let swipe: usize = (0..40).map(|_| whole_steps(&mut way, 4.0)).sum();
        assert_eq!((swipe, way), (3, 10.0));
        assert_eq!((whole_steps(&mut way, -49.0), way), (0, -49.0));
    }

    #[cfg(feature = "video")]
    #[test]
    fn the_slider_takes_whole_points_from_its_bottom_and_the_wheel_steps_inside_its_range() {
        let tr = rect(0.0, 0.0, style::SLIDER_W, 100.0);
        assert_eq!(volume_at(100.0, tr), 0.0);
        assert_eq!(volume_at(50.0, tr), 50.0);
        assert_eq!(volume_at(23.6, tr), 76.0);
        assert_eq!(volume_at(-40.0, tr), 100.0);
        assert_eq!(volume_at(500.0, tr), 0.0);
        assert_eq!(volume_at(5.0, rect(0.0, 5.0, 12.0, 0.0)), 0.0);
        assert_eq!(volume_stepped(50.0, true), 55.0);
        assert_eq!(volume_stepped(98.0, true), 100.0);
        assert_eq!(volume_stepped(3.0, false), 0.0);
        // a core made louder by its own keys stays there on a step up, and steps down from it
        assert_eq!(volume_stepped(120.0, true), 120.0);
        assert_eq!(volume_stepped(120.0, false), 115.0);
    }
}
