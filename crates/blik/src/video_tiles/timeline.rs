//! A video tile's own strip (T-479, T-473, T-480; D-403, DESIGN 40.10): a tile's core
//! runs no osc and no scripts, and blik draws along the tile's bottom one bar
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
//! below the top row's place. A wheel turn over the picture or a key that changes the volume raises strip and
//! slider for 2 s, wherever the pointer is (T-524, D-435); a seek by key raises the strip.
//!
//! On a tile under `style::TILE_NARROW` back and forward go to the row's more list, then previous
//! and next once the band would be under `BAND_LEAST` (`buttons::strip_buttons`).

use std::time::{Duration, Instant};

use eframe::egui;

use super::buttons::{sound_click, sound_face, strip_buttons, TileButton, MIN_TILE};
use crate::glyph::{glyph_button, Look, SHOWN_FOR};
use crate::strip_parts::{
    column, draw_band, draw_slider, draw_time_plate, px, time_at, track, volume_at, volume_stepped,
    wheel_steps,
};
use crate::{chrome, style, App};
use blik_core::units;

/// The band's least width: past it previous and next leave the strip.
pub(crate) const BAND_LEAST: f32 = 20.0 * style::STEP;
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
    let column = column(sound, r.min.y);
    Layout {
        strip,
        buttons,
        band,
        sound,
        column,
    }
}

/// Whose strip: the tile's under the pointer (or the only one), or another's that a key woke (T-524).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Which {
    Pointed,
    Woken,
}

/// The lines last printed under `--verbose` for one of the two strips.
#[derive(Debug, Clone, Default)]
pub(crate) struct Said {
    strip: Option<String>,
    slider: Option<String>,
}

impl Said {
    /// What it is now, a line where it changed; None is hidden.
    pub(crate) fn say(&mut self, strip: Option<String>, slider: Option<String>) {
        let two = [
            (&mut self.strip, strip, "blik: tile strip hidden"),
            (&mut self.slider, slider, "blik: tile slider hidden"),
        ];
        // a slider goes before its strip
        for (was, now, hidden) in two.into_iter().rev() {
            if *was != now {
                println!("{}", now.as_deref().unwrap_or(hidden));
                *was = now;
            }
        }
    }
}

/// What the strip drew this frame: its bar's rect and the slider's column while raised (presses and
/// the wheel on either reach no mpv), and a button click to run as the row's.
pub(crate) struct Strip {
    pub(crate) rect: egui::Rect,
    pub(crate) column: Option<egui::Rect>,
    pub(crate) click: Option<TileButton>,
}

impl App {
    /// Tile `i`'s strip (T-479) in its shown rect `r`, the pointer last moved over the tile at
    /// `moved_at`: drawn while its row would show (`SHOWN_FOR` after a move), while the pointer is on
    /// the strip or its raised slider, while a press on it is held and `SHOWN_FOR` after a key or a wheel turn
    /// it answers. `Which::Woken`: the strip of a tile the pointer is not on.
    pub(crate) fn tile_strip(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        (i, r, moved_at): (usize, egui::Rect, Instant),
        which: Which,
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
        // T-524: a wheel turn or a key that changed the volume raises it too
        let left_of = |at: Option<Instant>| {
            at.map_or(Duration::ZERO, |t| SHOWN_FOR.saturating_sub(t.elapsed()))
        };
        let turned = left_of(v.volume_key());
        let raised = at.column.is_some()
            && (hover.is_some_and(|p| at.sound.contains(p))
                || (t.slider_for == Some(n) && hover.is_some_and(on_column))
                || (down && t.volume_sent.is_some_and(|(m, _)| m == n))
                || !turned.is_zero());
        let column = at.column.filter(|_| raised);
        if which == Which::Pointed {
            t.slider_for = if raised {
                Some(n)
            } else {
                t.slider_for.filter(|m| *m != n)
            };
        }
        let on =
            hover.is_some_and(|p| at.strip.contains(p) || column.is_some_and(|c| c.contains(p)));
        let left = left_of(Some(moved_at).max(tile.woken()));
        if left.is_zero() && !on && !held {
            return None;
        }
        if !on && !held {
            ctx.request_repaint_after(left);
        }
        if !turned.is_zero() {
            ctx.request_repaint_after(turned);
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
        let wheel = wheel_steps(ctx, "timeline");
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
        let narrow = r.width() < style::TILE_NARROW;
        draw_band(&painter, at.band, v.time_pos(), duration, &[], narrow);
        // the pointer on the band: its line there, its time on a plate above
        if let (Some(p), Some(d)) = (hover.filter(|p| at.band.contains(*p)), duration) {
            let text = units::clock(time_at(p.x, at.band, d));
            draw_time_plate(&painter, r, at.band, p.x, text);
        }
        if let Some(c) = column {
            draw_slider(&painter, c, volume, muted);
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
            let slid = column.map(|c| format!("blik: tile {n} slider at {}", px(c, ppp)));
            t.said[which as usize].say(Some(said), slid);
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
    use crate::strip_parts::COLUMN_BOTTOM;
    use TileButton::*;

    fn rect(x: f32, y: f32, w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h))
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
