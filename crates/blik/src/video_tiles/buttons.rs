//! The buttons inside each tile (T-366, DESIGN 40.4, D-360): one row at the tile's top-right, drawn by
//! blik over its picture or video while the pointer is over the tile and has moved in the last 2 s.
//! A click focuses the tile and reaches no mpv; each button runs what its key does on that tile.

use std::time::{Duration, Instant};

use blik_core::config::TileSound;
use blik_core::Command;
use eframe::egui;

use crate::video_tiles::To;
use crate::{chrome, style, App};

/// The row hides this long after the pointer stops.
pub(crate) const SHOWN_FOR: Duration = Duration::from_secs(2);

/// A tile under this height shows no row.
const MIN_TILE: f32 = 15.0 * style::STEP;

/// The row's distance from the tile's right edge: past uosc's volume column on every video tile (40 px
/// wide, 20 px in; SURVEY), since blik cannot tell which cores loaded uosc; else a plate's margin.
const BESIDE_UOSC: f32 = 16.0 * style::STEP;
const BESIDE_EDGE: f32 = 2.0 * style::STEP;

/// What a tile's button does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TileButton {
    /// The controller's button at this index of `App::tile_ctls` (T-367, D-361).
    Ctl(u8),
    Grid,
    Prev,
    /// The core's `LEFT` on a video tile (mpv's 5 s back, or the user's input.conf; D-372).
    Back,
    Pause,
    /// The core's `RIGHT` on a video tile.
    Forward,
    Next,
    Info,
    Sound,
    /// The big place, alt+b (D-275, D-372).
    Big,
    Maximize,
    Close,
}

impl TileButton {
    fn name(self) -> &'static str {
        match self {
            TileButton::Ctl(_) => "ctl",
            TileButton::Grid => "grid",
            TileButton::Prev => "prev",
            TileButton::Back => "back",
            TileButton::Pause => "pause",
            TileButton::Forward => "forward",
            TileButton::Next => "next",
            TileButton::Info => "info",
            TileButton::Sound => "sound",
            TileButton::Big => "big",
            TileButton::Maximize => "maximize",
            TileButton::Close => "close",
        }
    }

    /// The icon, the face without the icon font, the words (tooltip and screen reader).
    fn faces(self, playing: bool, picture: bool) -> (&'static str, &'static str, &'static str) {
        match self {
            // drawn from the controller's own face and label (`tile_row`)
            TileButton::Ctl(_) => ("", "?", ""),
            TileButton::Grid => ("grid-four", "grid", "the tile's list as a grid (F8)"),
            TileButton::Prev => ("caret-left", "<", "previous"),
            TileButton::Back => ("rewind", "<<", "back (Left)"),
            TileButton::Forward => ("fast-forward", ">>", "forward (Right)"),
            TileButton::Pause if picture && playing => ("pause", "stop", "stop the slideshow"),
            TileButton::Pause if picture => ("play", "show", "start the slideshow"),
            TileButton::Pause if playing => ("pause", "pause", "pause"),
            TileButton::Pause => ("play", "play", "play"),
            TileButton::Next => ("caret-right", ">", "next"),
            TileButton::Info => ("info", "i", "info (i)"),
            TileButton::Sound => ("speaker-high", "sound", "sound here (m)"),
            TileButton::Big => ("number-square-one", "1", "the big place (alt+b)"),
            TileButton::Maximize => ("arrows-out", "max", "fill the window, and back (alt+enter)"),
            TileButton::Close => ("x", "x", "close the tile (q)"),
        }
    }
}

/// The buttons a tile shows, left to right (DESIGN 40.4): the grid only on a view tile, back / forward
/// and the sound only where a video plays, the big place and maximize only beside another tile.
pub(crate) fn tile_buttons(view: bool, video: bool, tiles: usize) -> Vec<TileButton> {
    let mut out = Vec::new();
    if view {
        out.push(TileButton::Grid);
    }
    out.push(TileButton::Prev);
    if video {
        out.push(TileButton::Back);
    }
    out.push(TileButton::Pause);
    if video {
        out.push(TileButton::Forward);
    }
    out.extend([TileButton::Next, TileButton::Info]);
    if video {
        out.push(TileButton::Sound);
    }
    if tiles > 1 {
        out.extend([TileButton::Big, TileButton::Maximize]);
    }
    out.push(TileButton::Close);
    out
}

/// A row too wide for its tile drops buttons from the left: the controller's first, then grid, info,
/// the big place, previous / next, back / forward; maximize and close stay (DESIGN 40.4). `fits` is how many buttons the tile has
/// room for.
pub(crate) fn fitted(mut row: Vec<TileButton>, fits: usize) -> Vec<TileButton> {
    while row.len() > fits {
        match row.iter().position(|b| matches!(b, TileButton::Ctl(_))) {
            Some(k) => {
                row.remove(k);
            }
            None => break,
        }
    }
    for drop in [
        TileButton::Grid,
        TileButton::Info,
        TileButton::Big,
        TileButton::Prev,
        TileButton::Next,
        TileButton::Back,
        TileButton::Forward,
        TileButton::Sound,
        TileButton::Pause,
    ] {
        if row.len() <= fits {
            break;
        }
        row.retain(|b| *b != drop);
    }
    row
}

impl App {
    /// The hovered tile's row (T-366): drawn while the pointer is over tile `i`'s shown rect `r` and
    /// moved within `SHOWN_FOR`; the row's rect (its clicks reach no mpv) and the click, if any.
    pub(crate) fn tile_row(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        i: usize,
        r: egui::Rect,
        moved_at: Instant,
    ) -> (Option<egui::Rect>, Option<TileButton>) {
        let icons = self.load_icons(ctx);
        let verbose = self.verbose;
        let ctls = self.tile_ctls(i);
        let Some(t) = self.video_tiles.as_ref() else {
            return (None, None);
        };
        let Some(tile) = t.tiles.get(i) else {
            return (None, None);
        };
        let left = SHOWN_FOR.saturating_sub(moved_at.elapsed());
        // clip screens keep their own transport (D-296): a tile's pause or next would go around it
        if left.is_zero() || r.height() < MIN_TILE || t.reorder.is_some() || t.clip_screens_open() {
            return (None, None);
        }
        ctx.request_repaint_after(left);
        let view = tile.view.as_ref();
        let video = self.tile_shows_video(i);
        let picture = view.is_some() && !video;
        let playing = match view {
            Some(v) => v.view_playing(),
            None => tile
                .video
                .as_ref()
                .is_some_and(|v| v.paused() == Some(false)),
        };
        let side = style::TILES_BAR_BUTTON;
        let inset = if video { BESIDE_UOSC } else { BESIDE_EDGE };
        let room = ((r.width() - inset - BESIDE_EDGE) / (side + style::STEP))
            .floor()
            .max(0.0) as usize;
        let mut all: Vec<TileButton> = (0..ctls.len().min(usize::from(u8::MAX)))
            .map(|k| TileButton::Ctl(k as u8))
            .collect();
        all.extend(tile_buttons(view.is_some(), video, t.tiles.len()));
        let row = fitted(all, room);
        let n = tile.n;
        let width = row.len() as f32 * (side + style::STEP);
        let rect = egui::Rect::from_min_size(
            egui::pos2(r.max.x - inset - width, r.min.y + BESIDE_EDGE),
            egui::vec2(width, side),
        );
        // laid out from the row's right end leftwards: a face wider than its square (a build
        // without `chrome-icons` shows words) grows the row into the tile, never past its edge
        let mut strip = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::right_to_left(egui::Align::Center))
                .id_salt(("blik-tile-row", n)),
        );
        strip.set_clip_rect(r);
        strip.spacing_mut().item_spacing.x = style::STEP;
        let mut picked = None;
        let mut placed = Vec::new();
        for b in row.iter().rev() {
            let (face, words, name) = match b {
                TileButton::Ctl(k) => {
                    let c = &ctls[usize::from(*k)];
                    (
                        c.face(icons, style::BODY),
                        c.label.clone(),
                        format!("ctl:{}", c.id),
                    )
                }
                _ => {
                    let (icon, short, words) = b.faces(playing, picture);
                    (
                        chrome::face(icon, short, icons, style::BODY),
                        words.to_string(),
                        b.name().to_string(),
                    )
                }
            };
            let resp = strip
                .add(egui::Button::new(face).min_size(egui::vec2(side, side)))
                .on_hover_text(words.as_str());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
            if resp.clicked() {
                picked = Some(*b);
            }
            placed.push((name, resp.rect));
        }
        placed.reverse();
        // the presses the row keeps from the tile: where its buttons are, inside the tile
        let rect = placed
            .iter()
            .fold(egui::Rect::NOTHING, |a, (_, b)| a.union(*b))
            .intersect(r);
        if verbose {
            let ppp = ctx.pixels_per_point();
            let line: Vec<String> = placed
                .iter()
                .map(|(name, r)| {
                    format!(
                        "{name} at {},{},{},{}",
                        (r.min.x * ppp).round(),
                        (r.min.y * ppp).round(),
                        (r.width() * ppp).round(),
                        (r.height() * ppp).round()
                    )
                })
                .collect();
            let line = format!("blik: tile {n} buttons {}", line.join("; "));
            if let Some(t) = self.video_tiles.as_mut() {
                if t.row_logged.as_deref() != Some(line.as_str()) {
                    println!("{line}");
                    t.row_logged = Some(line);
                }
            }
        }
        (Some(rect), picked)
    }

    /// A tile button's click (T-366): the tile takes the focus, then the button does what its key does
    /// there. A view tile's previous / next / pause / info / grid are its own view's (D-278).
    pub(crate) fn tile_button(&mut self, i: usize, b: TileButton, ctx: &egui::Context) {
        // a controller's button: its message on the tile's own socket, nothing else (D-361)
        if let TileButton::Ctl(k) = b {
            if let Some(c) = self.tile_ctls(i).get(usize::from(k)) {
                self.ctl_click(To::Tile(i), c);
            }
            return;
        }
        let verbose = self.verbose;
        let sound_all = self.tiles_cfg.sound == TileSound::All;
        let Some(t) = self.video_tiles.as_mut() else {
            return;
        };
        let Some(n) = t.tiles.get(i).map(|x| x.n) else {
            return;
        };
        if verbose {
            println!("blik: tile {n} button {}", b.name());
        }
        if t.focus != i {
            t.focus = i;
            t.sound_for = None;
        }
        let tile = &mut t.tiles[i];
        if let Some(view) = tile.view.as_mut() {
            match b {
                TileButton::Grid => view.execute(Command::ToggleGrid, ctx),
                TileButton::Prev => view.execute(Command::Prev, ctx),
                TileButton::Next => view.execute(Command::Next, ctx),
                TileButton::Info => view.execute(Command::ToggleInfo, ctx),
                TileButton::Pause => {
                    match view.video.as_ref().filter(|_| view.video_shown().is_some()) {
                        Some(v) => v.cycle_pause(),
                        None => view.execute(Command::ToggleSlideshow, ctx),
                    }
                }
                TileButton::Sound if sound_all => {
                    if let Some(v) = view.video.as_ref().filter(|_| view.video_shown().is_some()) {
                        v.key("m");
                    }
                }
                // the core's own arrows (D-372), so the button seeks as the key does there
                TileButton::Back | TileButton::Forward => {
                    if let Some(v) = view.video.as_ref().filter(|_| view.video_shown().is_some()) {
                        v.key(if b == TileButton::Back {
                            "LEFT"
                        } else {
                            "RIGHT"
                        });
                    }
                }
                TileButton::Ctl(_)
                | TileButton::Sound
                | TileButton::Big
                | TileButton::Maximize
                | TileButton::Close => {}
            }
        } else if let Some(v) = tile.video.as_ref() {
            match b {
                TileButton::Prev => v.command_soon(&["playlist-prev"]),
                TileButton::Next => v.command_soon(&["playlist-next"]),
                TileButton::Pause => v.cycle_pause(),
                TileButton::Sound if sound_all => v.key("m"),
                TileButton::Back => v.key("LEFT"),
                TileButton::Forward => v.key("RIGHT"),
                _ => {}
            }
        }
        match b {
            TileButton::Info
                if self
                    .video_tiles
                    .as_ref()
                    .is_some_and(|t| t.tiles[i].view.is_none()) =>
            {
                self.execute(Command::ToggleInfo, ctx);
            }
            TileButton::Big => self.tiles_command(Command::TileBig, ctx),
            TileButton::Maximize => self.tiles_command(Command::TileFill, ctx),
            TileButton::Close => self.tiles_command(Command::TileClose, ctx),
            _ => ctx.request_repaint(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TileButton::*;

    #[test]
    fn a_tile_shows_the_buttons_its_kind_has() {
        assert_eq!(
            tile_buttons(false, true, 3),
            vec![Prev, Back, Pause, Forward, Next, Info, Sound, Big, Maximize, Close]
        );
        assert_eq!(
            tile_buttons(true, false, 2),
            vec![Grid, Prev, Pause, Next, Info, Big, Maximize, Close]
        );
        assert_eq!(
            tile_buttons(false, true, 1),
            vec![Prev, Back, Pause, Forward, Next, Info, Sound, Close]
        );
    }

    #[test]
    fn a_narrow_tile_drops_the_controllers_buttons_first() {
        let mut all = vec![Ctl(0), Ctl(1)];
        all.extend(tile_buttons(false, true, 2));
        assert_eq!(fitted(all.clone(), 12), all);
        assert_eq!(fitted(all.clone(), 11)[0], Ctl(1));
        assert_eq!(fitted(all, 10), tile_buttons(false, true, 2));
    }

    #[test]
    fn a_narrow_tile_drops_grid_info_then_previous_and_next_keeping_maximize_and_close() {
        let all = tile_buttons(true, true, 2);
        assert_eq!(fitted(all.clone(), 11), all);
        assert_eq!(
            fitted(all.clone(), 8),
            vec![Prev, Back, Pause, Forward, Next, Sound, Maximize, Close]
        );
        assert_eq!(
            fitted(all.clone(), 6),
            vec![Back, Pause, Forward, Sound, Maximize, Close]
        );
        assert_eq!(fitted(all.clone(), 4), vec![Pause, Sound, Maximize, Close]);
        assert_eq!(fitted(all, 2), vec![Maximize, Close]);
    }
}
