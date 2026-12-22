//! A video tile's own strip (T-479, T-473, T-480; D-403, DESIGN 40.10): under `[video] tile_ui =
//! "blik"` a tile's core runs no osc and no scripts, and blik draws along the tile's bottom one bar
//! (60 % black, `style::TILE_STRIP` tall): previous, back, pause, forward and next at its left, the
//! band in the middle, the sound icon at its right. The strip shows with the tile's button row (T-366)
//! and stays while the pointer is on it or holds it.
//!
//! The band: its played part lighter with a head at the played point, the elapsed time at its left,
//! the remaining at its right; a press or a drag seeks there (`seek S absolute`), the wheel is the
//! core's own, as anywhere else on the tile; the time under the pointer shows on a plate above it.
//!
//! The sound: a click is the row's sound button (the sound here, or mute under `sound = "all"`);
//! while the pointer is on it, or on the column it raised, a slider rises above it (VOL-B), its level
//! on top; a press or a drag on it, or the wheel (5 a step), sets the core's `volume`. The column stops
//! below the top row's place.
//!
//! On a tile under `style::TILE_NARROW` back and forward go to the row's more list, then previous
//! and next once the band would be under `BAND_LEAST` (`buttons::strip_buttons`).

use std::time::Instant;

use eframe::egui;

use super::buttons::{sound_click, sound_face, strip_buttons, TileButton, MIN_TILE};
use super::PLATE_PAD;
use crate::glyph::{glyph_button, Look, SHOWN_FOR};
use crate::{chrome, style, App};
use blik_core::units;

/// The band's least width: past it previous and next leave the strip.
pub(crate) const BAND_LEAST: f32 = 20.0 * style::STEP;
/// The slider's column under this height is not raised (the wheel on the sound icon still steps).
const COLUMN_LEAST: f32 = 12.0 * style::STEP;
/// The column's room above its track for the level, and below it.
const COLUMN_TOP: f32 = 5.0 * style::STEP;
const COLUMN_BOTTOM: f32 = 2.0 * style::STEP;
/// A wheel step on the sound, in mpv's volume points.
const VOLUME_STEP: f64 = 5.0;
/// The slider's full mark, mpv's 100; a louder core (its `volume-max` is 130) fills it.
const VOLUME_FULL: f64 = 100.0;

/// Where the strip's parts lie in a tile.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layout {
    /// The bar, the tile's whole width along its bottom.
    pub(crate) strip: egui::Rect,
    /// The buttons left of the band, left to right.
    pub(crate) buttons: Vec<(TileButton, egui::Rect)>,
    pub(crate) band: egui::Rect,
    pub(crate) sound: egui::Rect,
    /// The slider's column above the sound icon, None on a tile too low for it.
    pub(crate) column: Option<egui::Rect>,
}

/// The strip's parts in tile rect `r` (a tile playing a video: `video`).
pub(crate) fn layout(r: egui::Rect, video: bool) -> Layout {
    let side = style::TILE_STRIP;
    let strip = egui::Rect::from_min_max(egui::pos2(r.min.x, r.max.y - side), r.max);
    let square =
        |x: f32| egui::Rect::from_min_size(egui::pos2(x, strip.min.y), egui::vec2(side, side));
    let buttons: Vec<(TileButton, egui::Rect)> = strip_buttons(video, r.width())
        .0
        .into_iter()
        .enumerate()
        .map(|(k, b)| (b, square(r.min.x + side * k as f32)))
        .collect();
    let sound = square(r.max.x - side);
    let band_left = buttons.last().map_or(r.min.x, |(_, b)| b.max.x);
    let band = egui::Rect::from_min_max(
        egui::pos2(band_left, strip.min.y),
        egui::pos2(sound.min.x.max(band_left), r.max.y),
    );
    let high = (r.height() - side - style::SLIDER_ROOM).min(style::SLIDER_MOST);
    let column = (high >= COLUMN_LEAST).then(|| {
        egui::Rect::from_min_max(
            egui::pos2(sound.min.x, strip.min.y - high),
            egui::pos2(r.max.x, strip.min.y),
        )
    });
    Layout {
        strip,
        buttons,
        band,
        sound,
        column,
    }
}

/// The slider's track in its column: `style::SLIDER_W` wide in its middle, below the level.
pub(crate) fn track(column: egui::Rect) -> egui::Rect {
    egui::Rect::from_min_max(
        egui::pos2(
            column.center().x - style::SLIDER_W / 2.0,
            column.min.y + COLUMN_TOP,
        ),
        egui::pos2(
            column.center().x + style::SLIDER_W / 2.0,
            column.max.y - COLUMN_BOTTOM,
        ),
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

/// What the strip drew this frame: its bar's rect and the slider's column while raised (presses and
/// the wheel on either reach no mpv), and a button click to run as the row's.
pub(crate) struct Strip {
    pub(crate) rect: egui::Rect,
    pub(crate) column: Option<egui::Rect>,
    pub(crate) click: Option<TileButton>,
}

/// A rect as `--verbose` says it: physical pixels, `x,y,w,h`.
fn px(b: egui::Rect, ppp: f32) -> String {
    format!(
        "{},{},{},{}",
        (b.min.x * ppp).round(),
        (b.min.y * ppp).round(),
        (b.width() * ppp).round(),
        (b.height() * ppp).round()
    )
}

impl App {
    /// Tile `i`'s strip (T-479) in its shown rect `r`, the pointer last moved over the tile at
    /// `moved_at`: drawn while its row would show (`SHOWN_FOR` after a move), while the pointer is on
    /// the strip or its raised slider and while a press on it is held.
    pub(crate) fn tile_strip(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        i: usize,
        r: egui::Rect,
        moved_at: Instant,
    ) -> Option<Strip> {
        let icons = self.load_icons(ctx);
        let verbose = self.verbose;
        let sound_all = self.tiles_cfg.sound == blik_core::config::TileSound::All;
        let t = self.video_tiles.as_mut()?;
        let has_sound = t.focus == i;
        let tile = t.tiles.get(i)?;
        if tile.view.is_some()
            || r.height() < MIN_TILE
            || t.reorder.is_some()
            || t.clip_screens_open()
        {
            return None;
        }
        // T-478: as the row, laid out once the icon font is live, never with word faces first
        if cfg!(feature = "chrome-icons") && !icons {
            return None;
        }
        let v = tile.video.as_ref()?;
        let n = tile.n;
        let at = layout(r, true);
        let hover = ctx.input(|x| x.pointer.hover_pos());
        let down = ctx.input(|x| x.pointer.primary_down());
        let held = down
            && (t.line_sent.is_some_and(|(m, _)| m == n)
                || t.volume_sent.is_some_and(|(m, _)| m == n));
        // the slider: raised by the pointer on the sound icon, kept while it is on the column or a
        // press on the column is held
        let on_column = |p: egui::Pos2| at.column.is_some_and(|c| c.contains(p));
        let raised = at.column.is_some()
            && (hover.is_some_and(|p| at.sound.contains(p))
                || (t.slider_for == Some(n) && hover.is_some_and(on_column))
                || (down && t.volume_sent.is_some_and(|(m, _)| m == n)));
        let column = at.column.filter(|_| raised);
        t.slider_for = if raised {
            Some(n)
        } else {
            t.slider_for.filter(|m| *m != n)
        };
        let on =
            hover.is_some_and(|p| at.strip.contains(p) || column.is_some_and(|c| c.contains(p)));
        let left = SHOWN_FOR.saturating_sub(moved_at.elapsed());
        if left.is_zero() && !on && !held {
            return None;
        }
        if !on && !held {
            ctx.request_repaint_after(left);
        }
        let painter = ui.painter().with_clip_rect(r);
        painter.rect_filled(at.strip, 0.0, style::TILE_STRIP_FILL);
        // the buttons, bare on the bar (T-472's press look)
        let playing = v.paused() == Some(false);
        let muted = v.muted() == Some(true);
        let mut click = None;
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(at.strip)
                .id_salt(("blik-tile-strip", n)),
        );
        child.set_clip_rect(r);
        let look = Look {
            rest: None,
            bar: true,
            lit: false,
            off: false,
            ink: None,
        };
        // T-488 (D-406): the speaker mutes the tile that has the sound, and gives it to another
        let (sound_icon, sound_words) = sound_face(sound_click(sound_all, has_sound), muted);
        let faces = at
            .buttons
            .iter()
            .map(|(b, rect)| {
                let (icon, short, words) = b.faces(playing, false);
                (*b, *rect, icon, short, words)
            })
            .chain([(
                TileButton::Sound,
                at.sound,
                sound_icon,
                "sound",
                sound_words,
            )]);
        for (b, rect, icon, short, words) in faces {
            let face = chrome::face(icon, short, icons, style::STRIP_ICON);
            let id = egui::Id::unique("blik-tile-strip").with((n, b.name()));
            if glyph_button(&mut child, rect, id, face, words, look).clicked() {
                click = Some(b);
            }
        }
        // the band: a press or a drag seeks, once per pointer place
        let band_resp = ui.interact(
            at.band,
            egui::Id::unique("blik-tile-band").with(n),
            egui::Sense::click_and_drag(),
        );
        let col_resp = column.map(|c| {
            ui.interact(
                c,
                egui::Id::unique("blik-tile-slider").with(n),
                egui::Sense::click_and_drag(),
            )
        });
        let band_down = band_resp.is_pointer_button_down_on();
        let col_down = col_resp
            .as_ref()
            .is_some_and(egui::Response::is_pointer_button_down_on);
        // a press on the band or the slider focuses the tile, as a click on it does
        if (band_down || col_down) && t.focus != i {
            t.focus = i;
            t.sound_for = None;
            if verbose {
                println!("blik: tile focus {n}");
            }
        }
        let duration = v.duration().filter(|d| *d > 0.0);
        match (band_down, band_resp.interact_pointer_pos(), duration) {
            (true, Some(p), Some(d)) => {
                if t.line_sent != Some((n, p.x)) {
                    t.line_sent = Some((n, p.x));
                    let s = time_at(p.x, at.band, d);
                    v.command_soon(&["seek", &format!("{s:.3}"), "absolute"]);
                    if verbose {
                        println!("blik: tile {n} seek {s:.2}");
                    }
                }
            }
            (false, ..) if t.line_sent.is_some_and(|(m, _)| m == n) => t.line_sent = None,
            _ => {}
        }
        // the slider: a press or a drag sets the volume, once per pointer place
        let mut volume = v.volume();
        let col_pos = col_resp
            .as_ref()
            .and_then(egui::Response::interact_pointer_pos);
        match (col_down, col_pos, column) {
            (true, Some(p), Some(c)) => {
                if t.volume_sent != Some((n, p.y)) {
                    t.volume_sent = Some((n, p.y));
                    let want = volume_at(p.y, track(c));
                    v.command_soon(&["set", "volume", &format!("{want:.0}")]);
                    volume = Some(want);
                    if verbose {
                        println!("blik: tile {n} volume {want:.0}");
                    }
                }
            }
            (false, ..) if t.volume_sent.is_some_and(|(m, _)| m == n) => t.volume_sent = None,
            _ => {}
        }
        // the wheel: on the sound or its slider a step each, on the band the core's own (mpv's seek)
        let wheel: Vec<bool> = ctx.input(|x| {
            x.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::MouseWheel { delta, .. } if delta.y != 0.0 => Some(delta.y > 0.0),
                    _ => None,
                })
                .collect()
        });
        if let Some(p) = hover.filter(|_| !wheel.is_empty()) {
            if at.sound.contains(p) || column.is_some_and(|c| c.contains(p)) {
                if let Some(mut now) = volume {
                    for up in &wheel {
                        now = volume_stepped(now, *up);
                    }
                    v.command_soon(&["set", "volume", &format!("{now:.0}")]);
                    volume = Some(now);
                    if verbose {
                        println!("blik: tile {n} volume {now:.0}");
                    }
                }
            } else if at.band.contains(p) {
                for up in &wheel {
                    v.key(if *up { "WHEEL_UP" } else { "WHEEL_DOWN" });
                }
            }
        }
        // the band: the played part, its head, the times at its ends
        let played = match (v.time_pos(), duration) {
            (Some(p), Some(d)) => ((p / d) as f32).clamp(0.0, 1.0),
            _ => 0.0,
        };
        let head_x = at.band.min.x + at.band.width() * played;
        painter.rect_filled(
            egui::Rect::from_min_max(at.band.min, egui::pos2(head_x, at.band.max.y)),
            0.0,
            style::BAND_PLAYED,
        );
        painter.rect_filled(
            egui::Rect::from_center_size(
                egui::pos2(head_x, at.band.center().y),
                egui::vec2(style::BAND_HEAD_W, at.band.height()),
            ),
            0.0,
            style::BAND_HEAD,
        );
        if let (Some(p), Some(d)) = (v.time_pos(), duration) {
            let size = if r.width() < style::TILE_NARROW {
                style::BAND_TIME_NARROW
            } else {
                style::BAND_TIME
            };
            let (gone, left) = band_times(p, d);
            let font = style::prop(size);
            let gone = painter.layout_no_wrap(gone, font.clone(), style::OSD_TEXT);
            let left = painter.layout_no_wrap(left, font, style::OSD_TEXT);
            // both or neither: a band too short for them keeps its fill alone
            if gone.size().x + left.size().x + 4.0 * style::PAD <= at.band.width() {
                let y = at.band.center().y - gone.size().y / 2.0;
                painter.galley(
                    egui::pos2(at.band.min.x + style::PAD, y),
                    gone,
                    style::OSD_TEXT,
                );
                let x = at.band.max.x - style::PAD - left.size().x;
                painter.galley(egui::pos2(x, y), left, style::OSD_TEXT);
            }
        }
        // the pointer on the band: its line there, its time on a plate above
        if let (Some(p), Some(d)) = (hover.filter(|p| at.band.contains(*p)), duration) {
            painter.vline(
                p.x,
                at.band.y_range(),
                egui::Stroke::new(1.0, style::BAND_POINTER),
            );
            let text = units::clock(time_at(p.x, at.band, d));
            let galley = painter.layout_no_wrap(text, style::prop(style::BODY), style::OSD_TEXT);
            let size = galley.size() + 2.0 * PLATE_PAD;
            let x = (p.x - size.x / 2.0).clamp(r.min.x, (r.max.x - size.x).max(r.min.x));
            let plate = egui::Rect::from_min_size(
                egui::pos2(x, at.band.min.y - size.y - style::STEP),
                size,
            );
            painter.rect_filled(plate, 3.0, style::OSD_PLATE);
            painter.galley(plate.min + PLATE_PAD, galley, style::OSD_TEXT);
        }
        // the slider: the column, its level on top, its track filled from the bottom
        if let Some(c) = column {
            let round = egui::CornerRadius {
                nw: 6,
                ne: 6,
                sw: 0,
                se: 0,
            };
            painter.rect_filled(c, round, style::TILE_STRIP_FILL);
            let level = painter.layout_no_wrap(
                level_label(volume, muted),
                style::prop(style::SLIDER_TEXT),
                style::OSD_TEXT,
            );
            let top = egui::pos2(
                c.center().x - level.size().x / 2.0,
                c.min.y + (COLUMN_TOP - level.size().y) / 2.0,
            );
            painter.galley(top, level, style::OSD_TEXT);
            let tr = track(c);
            let radius = style::SLIDER_W / 2.0;
            painter.rect_filled(tr, radius, style::SLIDER_TRACK);
            let heard = volume.map_or(0.0, |x| (x / VOLUME_FULL).clamp(0.0, 1.0) as f32);
            let fill = if muted {
                style::PROGRESS_MUTED
            } else {
                style::BAND_HEAD
            };
            let filled = egui::Rect::from_min_max(
                egui::pos2(tr.min.x, tr.max.y - tr.height() * heard),
                tr.max,
            );
            painter.rect_filled(filled, radius, fill);
        }
        if verbose {
            let ppp = ctx.pixels_per_point();
            let mut said = format!("blik: tile {n} strip");
            for (k, (b, rect)) in at.buttons.iter().enumerate() {
                let sep = if k == 0 { " " } else { "; " };
                said.push_str(&format!("{sep}{} at {}", b.name(), px(*rect, ppp)));
            }
            let sep = if at.buttons.is_empty() { " " } else { "; " };
            said.push_str(&format!(
                "{sep}band at {}; sound at {}",
                px(at.band, ppp),
                px(at.sound, ppp)
            ));
            if t.line_logged.as_deref() != Some(said.as_str()) {
                println!("{said}");
                t.line_logged = Some(said);
            }
            let slid = column.map(|c| format!("blik: tile {n} slider at {}", px(c, ppp)));
            if t.slider_logged != slid {
                match &slid {
                    Some(s) => println!("{s}"),
                    None => println!("blik: tile slider hidden"),
                }
                t.slider_logged = slid;
            }
        }
        Some(Strip {
            rect: at.strip,
            column,
            click,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TileButton::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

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

    #[test]
    fn a_wide_tile_has_five_buttons_the_band_and_the_sound_with_its_column_under_the_row() {
        let r = rect(10.0, 20.0, 640.0, 360.0);
        let at = layout(r, true);
        let s = style::TILE_STRIP;
        assert_eq!(at.strip, rect(10.0, 380.0 - s, 640.0, s));
        let names: Vec<TileButton> = at.buttons.iter().map(|(b, _)| *b).collect();
        assert_eq!(names, vec![Prev, Back, Pause, Forward, Next]);
        assert_eq!(at.buttons[0].1, rect(10.0, 380.0 - s, s, s));
        assert_eq!(at.buttons[4].1.max.x, 10.0 + 5.0 * s);
        assert_eq!(at.sound, rect(650.0 - s, 380.0 - s, s, s));
        assert_eq!(at.band.min.x, 10.0 + 5.0 * s);
        assert_eq!(at.band.max.x, 650.0 - s);
        // the column: 130 high on a tall tile, standing on the strip over the sound icon
        let c = at.column.expect("a tall tile raises a column");
        assert_eq!(
            c,
            rect(
                650.0 - s,
                380.0 - s - style::SLIDER_MOST,
                s,
                style::SLIDER_MOST
            )
        );
        let tr = track(c);
        assert_eq!(tr.width(), style::SLIDER_W);
        assert_eq!(tr.center().x, c.center().x);
        assert_eq!(tr.max.y, c.max.y - COLUMN_BOTTOM);
    }

    #[test]
    fn a_narrow_tile_sends_back_and_forward_away_then_previous_and_next() {
        let s = style::TILE_STRIP;
        let at = layout(rect(0.0, 0.0, 400.0, 180.0), true);
        let names: Vec<TileButton> = at.buttons.iter().map(|(b, _)| *b).collect();
        assert_eq!(names, vec![Prev, Pause, Next]);
        assert_eq!(strip_buttons(true, 400.0).1, vec![Back, Forward]);
        // a low tile's column stops under the row's place
        let c = at.column.expect("180 is tall enough for a column");
        assert_eq!(c.height(), 180.0 - s - style::SLIDER_ROOM);
        // a band under its least: pause alone stays
        let w = BAND_LEAST + 4.0 * s - 1.0;
        let at = layout(rect(0.0, 0.0, w, 100.0), true);
        let names: Vec<TileButton> = at.buttons.iter().map(|(b, _)| *b).collect();
        assert_eq!(names, vec![Pause]);
        assert_eq!(strip_buttons(true, w).1, vec![Prev, Back, Forward, Next]);
        // a tile too low for a column raises none
        assert_eq!(at.column, None);
        // a tile showing no video has no back and forward at any width
        assert_eq!(
            strip_buttons(false, 900.0),
            (vec![Prev, Pause, Next], vec![])
        );
    }
}
