//! A video tile's own timeline and volume (T-369, D-394): under `[video] tile_ui = "blik"` a tile's
//! core runs no osc and no scripts, and blik draws along the tile's bottom a line in the picture
//! slideshow line's look (`collage::progress_line`: a black track, a fill as far as the video has
//! played) with a volume line at its right. Both show with the tile's button row (T-366) and stay
//! while the pointer is on them or holds them. A press or a drag on the line seeks there (`seek S
//! absolute`), on the volume sets it; the wheel on the volume steps it, on the line it is the core's
//! own wheel, as anywhere else on the tile. The time under the pointer, or the volume, shows on a
//! plate above it.

use std::time::Instant;

use eframe::egui;

use super::buttons::{MIN_TILE, SHOWN_FOR};
use super::PLATE_PAD;
use crate::{style, App};

/// The strip along the tile's bottom that takes the pointer: the line and the volume in it.
const STRIP: f32 = 6.0 * style::STEP;
/// The fill's height at rest and under the pointer or a held button (the track is a pixel taller).
const LINE: f32 = style::STEP;
const LINE_HOVER: f32 = 2.0 * style::STEP;
/// The volume line's width, and its gap from the timeline and from the tile's right edge.
const VOLUME_W: f32 = 20.0 * style::STEP;
const VOLUME_GAP: f32 = 2.0 * style::STEP;
/// A tile narrower than this shows no volume: the line takes the width.
const MIN_FOR_VOLUME: f32 = 3.0 * VOLUME_W;
/// A wheel step on the volume, in mpv's volume points.
const VOLUME_STEP: f64 = 5.0;
/// The volume line's full mark, mpv's 100; a louder core (its `volume-max` is 130) fills it.
const VOLUME_FULL: f64 = 100.0;

/// The line's rect and the volume's (None on a narrow tile) in tile rect `r`, each the strip's full
/// height, for the pointer.
pub(crate) fn layout(r: egui::Rect) -> (egui::Rect, Option<egui::Rect>) {
    let strip = egui::Rect::from_min_max(egui::pos2(r.min.x, r.max.y - STRIP), r.max);
    if r.width() < MIN_FOR_VOLUME {
        return (strip, None);
    }
    let vol_right = r.max.x - VOLUME_GAP;
    let vol = egui::Rect::from_min_max(
        egui::pos2(vol_right - VOLUME_W, strip.min.y),
        egui::pos2(vol_right, r.max.y),
    );
    let line = egui::Rect::from_min_max(strip.min, egui::pos2(vol.min.x - VOLUME_GAP, r.max.y));
    (line, Some(vol))
}

/// The time at x in the line `line` of a video `duration` seconds long, inside 0 ..= duration.
pub(crate) fn time_at(x: f32, line: egui::Rect, duration: f64) -> f64 {
    let f = if line.width() > 0.0 {
        ((x - line.min.x) / line.width()).clamp(0.0, 1.0)
    } else {
        0.0
    };
    f64::from(f) * duration.max(0.0)
}

/// The volume at x in the volume line `vol`, 0 ..= `VOLUME_FULL`, whole points.
pub(crate) fn volume_at(x: f32, vol: egui::Rect) -> f64 {
    time_at(x, vol, VOLUME_FULL).round()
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

/// The plate's text over the line: the time under the pointer and the length, as mpv's OSD writes
/// them.
pub(crate) fn time_label(at: f64, duration: f64) -> String {
    format!("{} / {}", crate::clock(at), crate::clock(duration))
}

/// The plate's text over the volume.
pub(crate) fn volume_label(volume: Option<f64>, muted: bool) -> String {
    let v = volume.map_or_else(|| "?".to_string(), |v| format!("{v:.0}"));
    if muted {
        format!("volume {v}, muted")
    } else {
        format!("volume {v}")
    }
}

impl App {
    /// Tile `i`'s timeline and volume (T-369) in its shown rect `r`, the pointer last moved over the
    /// tile at `moved_at`: drawn while its row would show (`SHOWN_FOR` after a move), while the
    /// pointer is on the strip and while a press on it is held. Returns the strip's rect: presses
    /// and the wheel there reach no mpv.
    pub(crate) fn tile_timeline(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        i: usize,
        r: egui::Rect,
        moved_at: Instant,
    ) -> Option<egui::Rect> {
        let verbose = self.verbose;
        let fill = crate::color(
            self.slideshow_cfg
                .progress_color
                .unwrap_or(style::PROGRESS_FILL),
        );
        let t = self.video_tiles.as_mut()?;
        let tile = t.tiles.get(i)?;
        if tile.view.is_some()
            || r.height() < MIN_TILE
            || t.reorder.is_some()
            || t.clip_screens_open()
        {
            return None;
        }
        let v = tile.video.as_ref()?;
        let n = tile.n;
        let (line, vol) = layout(r);
        let strip = vol.map_or(line, |b| line.union(b));
        let hover = ctx.input(|x| x.pointer.hover_pos());
        let down = ctx.input(|x| x.pointer.primary_down());
        let on = hover.is_some_and(|p| strip.contains(p));
        let held = down
            && (t.line_sent.is_some_and(|(m, _)| m == n)
                || t.volume_sent.is_some_and(|(m, _)| m == n));
        let left = SHOWN_FOR.saturating_sub(moved_at.elapsed());
        if left.is_zero() && !on && !held {
            return None;
        }
        if !on && !held {
            ctx.request_repaint_after(left);
        }
        let line_resp = ui.interact(
            line,
            egui::Id::unique("blik-tile-line").with(n),
            egui::Sense::click_and_drag(),
        );
        let vol_resp = vol.map(|b| {
            ui.interact(
                b,
                egui::Id::unique("blik-tile-volume").with(n),
                egui::Sense::click_and_drag(),
            )
        });
        let line_down = line_resp.is_pointer_button_down_on();
        let vol_down = vol_resp
            .as_ref()
            .is_some_and(egui::Response::is_pointer_button_down_on);
        // a press on the strip focuses the tile, as a click on it does
        if (line_down || vol_down) && t.focus != i {
            t.focus = i;
            t.sound_for = None;
            if verbose {
                println!("blik: tile focus {n}");
            }
        }
        let duration = v.duration().filter(|d| *d > 0.0);
        // a press or a drag on the line seeks there, once per pointer place
        match (line_down, line_resp.interact_pointer_pos(), duration) {
            (true, Some(p), Some(d)) => {
                if t.line_sent != Some((n, p.x)) {
                    t.line_sent = Some((n, p.x));
                    let s = time_at(p.x, line, d);
                    v.command_soon(&["seek", &format!("{s:.3}"), "absolute"]);
                    if verbose {
                        println!("blik: tile {n} seek {s:.2}");
                    }
                }
            }
            (false, ..) if t.line_sent.is_some_and(|(m, _)| m == n) => t.line_sent = None,
            _ => {}
        }
        let mut volume = v.volume();
        let resp_pos = vol_resp
            .as_ref()
            .and_then(egui::Response::interact_pointer_pos);
        match (vol_down, resp_pos, vol) {
            (true, Some(p), Some(b)) => {
                if t.volume_sent != Some((n, p.x)) {
                    t.volume_sent = Some((n, p.x));
                    let want = volume_at(p.x, b);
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
        // the wheel: on the volume a step each, on the line the core's own wheel (mpv's seek)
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
            if vol.is_some_and(|b| b.contains(p)) {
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
            } else if line.contains(p) {
                for up in &wheel {
                    v.key(if *up { "WHEEL_UP" } else { "WHEEL_DOWN" });
                }
            }
        }
        // the lines, taller under the pointer or a held press
        let painter = ui.painter().with_clip_rect(r);
        let played = match (v.time_pos(), duration) {
            (Some(p), Some(d)) => (p / d) as f32,
            _ => 0.0,
        };
        let on_line = line_down || hover.is_some_and(|p| line.contains(p));
        let tall = |yes: bool| if yes { LINE_HOVER } else { LINE };
        crate::collage::progress_line(&painter, line, tall(on_line), played, fill);
        let muted = v.muted() == Some(true);
        if let Some(b) = vol {
            let on_vol = vol_down || hover.is_some_and(|p| b.contains(p));
            let heard = volume.map_or(0.0, |x| (x / VOLUME_FULL) as f32);
            let ink = if muted { style::PROGRESS_MUTED } else { fill };
            crate::collage::progress_line(&painter, b, tall(on_vol), heard, ink);
        }
        // the time under the pointer, or the volume, on a plate above it
        let label = match hover {
            Some(p) if line.contains(p) => duration.map(|d| time_label(time_at(p.x, line, d), d)),
            Some(p) if vol.is_some_and(|b| b.contains(p)) => Some(volume_label(volume, muted)),
            _ => None,
        };
        if let (Some(text), Some(p)) = (label, hover) {
            let galley = painter.layout_no_wrap(text, style::prop(style::BODY), style::OSD_TEXT);
            let size = galley.size() + 2.0 * PLATE_PAD;
            let x = (p.x - size.x / 2.0).clamp(r.min.x, (r.max.x - size.x).max(r.min.x));
            let plate =
                egui::Rect::from_min_size(egui::pos2(x, line.min.y - size.y - style::STEP), size);
            painter.rect_filled(plate, 3.0, style::OSD_PLATE);
            painter.galley(plate.min + PLATE_PAD, galley, style::OSD_TEXT);
        }
        if verbose {
            let ppp = ctx.pixels_per_point();
            let px = |b: egui::Rect| {
                format!(
                    "{},{},{},{}",
                    (b.min.x * ppp).round(),
                    (b.min.y * ppp).round(),
                    (b.width() * ppp).round(),
                    (b.height() * ppp).round()
                )
            };
            let mut said = format!("blik: tile {n} timeline at {}", px(line));
            if let Some(b) = vol {
                said.push_str(&format!("; volume at {}", px(b)));
            }
            if t.line_logged.as_deref() != Some(said.as_str()) {
                println!("{said}");
                t.line_logged = Some(said);
            }
        }
        Some(strip)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
    }

    #[test]
    fn x_on_the_line_is_the_time_there_inside_the_video() {
        let line = rect(100.0, 0.0, 200.0, STRIP);
        assert_eq!(time_at(100.0, line, 60.0), 0.0);
        assert_eq!(time_at(200.0, line, 60.0), 30.0);
        assert_eq!(time_at(300.0, line, 60.0), 60.0);
        // a drag past either end holds at that end
        assert_eq!(time_at(20.0, line, 60.0), 0.0);
        assert_eq!(time_at(900.0, line, 60.0), 60.0);
        // a line with no width, a video of no length
        assert_eq!(time_at(5.0, rect(5.0, 0.0, 0.0, 1.0), 60.0), 0.0);
        assert_eq!(time_at(200.0, line, -1.0), 0.0);
    }

    #[test]
    fn the_hover_says_the_time_and_the_length_as_mpv_does() {
        assert_eq!(time_label(5.4, 83.0), "00:05 / 01:23");
        assert_eq!(time_label(3723.0, 7200.0), "1:02:03 / 2:00:00");
        assert_eq!(volume_label(Some(70.0), false), "volume 70");
        assert_eq!(volume_label(Some(70.4), true), "volume 70, muted");
        assert_eq!(volume_label(None, false), "volume ?");
    }

    #[test]
    fn the_volume_takes_whole_points_and_the_wheel_steps_inside_its_range() {
        let vol = rect(0.0, 0.0, 80.0, STRIP);
        assert_eq!(volume_at(0.0, vol), 0.0);
        assert_eq!(volume_at(40.0, vol), 50.0);
        assert_eq!(volume_at(61.0, vol), 76.0);
        assert_eq!(volume_at(500.0, vol), 100.0);
        assert_eq!(volume_stepped(50.0, true), 55.0);
        assert_eq!(volume_stepped(98.0, true), 100.0);
        assert_eq!(volume_stepped(3.0, false), 0.0);
        // a core made louder by its own keys stays there on a step up, and steps down from it
        assert_eq!(volume_stepped(120.0, true), 120.0);
        assert_eq!(volume_stepped(120.0, false), 115.0);
    }

    #[test]
    fn the_strip_lies_along_the_bottom_with_the_volume_at_its_right_on_a_wide_tile() {
        let r = rect(10.0, 20.0, 400.0, 300.0);
        let (line, vol) = layout(r);
        let vol = vol.expect("a wide tile has a volume");
        assert_eq!(line.min, egui::pos2(10.0, 320.0 - STRIP));
        assert_eq!(line.max.y, 320.0);
        assert_eq!(vol.max, egui::pos2(410.0 - VOLUME_GAP, 320.0));
        assert_eq!(vol.width(), VOLUME_W);
        assert_eq!(vol.min.x - line.max.x, VOLUME_GAP);
        // a narrow tile: the line alone, the tile's whole width
        let (line, vol) = layout(rect(0.0, 0.0, MIN_FOR_VOLUME - 1.0, 300.0));
        assert!(vol.is_none());
        assert_eq!(line.width(), MIN_FOR_VOLUME - 1.0);
    }
}
