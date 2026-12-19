//! The buttons inside each tile (T-366, DESIGN 40.4, D-360): one row at the tile's top-right, drawn by
//! blik over its picture or video while the pointer is over the tile and has moved in the last 2 s.
//! A click focuses the tile and reaches no mpv; each button runs what its key does on that tile.

use std::time::{Duration, Instant};

use blik_core::config::{TileSound, TileUi};
use blik_core::Command;
use eframe::egui;

use crate::video_tiles::more::{self, MoreAt, MoreItem, MoreOpen};
use crate::video_tiles::To;
use crate::{chrome, style, App};

/// The row hides this long after the pointer stops.
pub(crate) const SHOWN_FOR: Duration = Duration::from_secs(2);

/// A tile under this height shows no row.
pub(crate) const MIN_TILE: f32 = 15.0 * style::STEP;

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
    /// The row's more button: the buttons that did not fit, in a list (T-390, D-374).
    More,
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
            TileButton::More => "more",
        }
    }

    /// The button a word names, as `name` writes it (T-369: uosc's controls line on a tile sends
    /// it); None for a controller's, the more button and any other word.
    pub(crate) fn from_name(word: &str) -> Option<TileButton> {
        [
            TileButton::Grid,
            TileButton::Prev,
            TileButton::Back,
            TileButton::Pause,
            TileButton::Forward,
            TileButton::Next,
            TileButton::Info,
            TileButton::Sound,
            TileButton::Big,
            TileButton::Maximize,
            TileButton::Close,
        ]
        .into_iter()
        .find(|b| b.name() == word)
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
            TileButton::More => ("dots-three", "...", "more buttons"),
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

/// The row a tile has room for (DESIGN 40.4, 40.9, D-374, D-377): `row` is the controller's buttons in
/// add order, then blik's; `kept` says which controller buttons (by index) are kept; `fits` how many
/// buttons the tile has room for. Kept buttons go first among the controller's. When all fit, all
/// show. Else a more button goes first and takes one place; maximize, close and the kept buttons stay,
/// blik's other buttons take the room next (dropping grid, info, the big place, previous / next, back /
/// forward, sound, pause in that order while short), then the controller's others in add order. A tile
/// too narrow even for the kept ones lists them, the last added first. Returns the row as drawn, left
/// to right, and the hidden buttons for the more list: the controller's in add order, then blik's in
/// row order.
/// T-406: `fitted` with as many places as fit `room` (points), each button `wide(b)` points with its
/// gap: a square for an icon, wider for the words a build without `chrome-icons` shows.
pub(crate) fn fitted_in(
    all: &[TileButton],
    kept: &[bool],
    room: f32,
    wide: impl Fn(&TileButton) -> f32,
) -> (Vec<TileButton>, Vec<TileButton>) {
    (0..=all.len())
        .rev()
        .map(|places| fitted(all.to_vec(), places, kept))
        .find(|(row, _)| row.iter().map(&wide).sum::<f32>() <= room)
        .unwrap_or_else(|| fitted(all.to_vec(), 0, kept))
}

pub(crate) fn fitted(
    row: Vec<TileButton>,
    fits: usize,
    kept: &[bool],
) -> (Vec<TileButton>, Vec<TileButton>) {
    let is_kept = |b: &TileButton| matches!(b, TileButton::Ctl(k) if kept.get(usize::from(*k)) == Some(&true));
    let (ctls, mut blik): (Vec<TileButton>, Vec<TileButton>) = row
        .into_iter()
        .partition(|b| matches!(b, TileButton::Ctl(_)));
    let (mut keep, others): (Vec<TileButton>, Vec<TileButton>) =
        ctls.iter().copied().partition(|b| is_kept(b));
    if ctls.len() + blik.len() <= fits {
        let mut row = keep;
        row.extend(others);
        row.extend(blik);
        return (row, Vec::new());
    }
    let room = fits.saturating_sub(1);
    let order = blik.clone();
    let mut hidden_blik = Vec::new();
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
        if blik.len() + keep.len() <= room {
            break;
        }
        if let Some(k) = blik.iter().position(|b| *b == drop) {
            hidden_blik.push(blik.remove(k));
        }
    }
    hidden_blik.sort_by_key(|b| order.iter().position(|x| x == b));
    // too narrow even for the kept ones: the last added go to the list first
    while blik.len() + keep.len() > room && keep.pop().is_some() {}
    let rest = room
        .saturating_sub(blik.len() + keep.len())
        .min(others.len());
    let mut shown = vec![TileButton::More];
    shown.extend_from_slice(&keep);
    shown.extend_from_slice(&others[..rest]);
    shown.extend(blik);
    let mut hidden: Vec<TileButton> = ctls.into_iter().filter(|b| !shown.contains(b)).collect();
    hidden.extend(hidden_blik);
    (shown, hidden)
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
        let n = tile.n;
        // the row stays while its more list is open (T-390)
        let listed = t.more.is_some_and(|m| m.at == MoreAt::Tile(n));
        let left = SHOWN_FOR.saturating_sub(moved_at.elapsed());
        // clip screens keep their own transport (D-296): a tile's pause or next would go around it
        if (left.is_zero() && !listed)
            || r.height() < MIN_TILE
            || t.reorder.is_some()
            || t.clip_screens_open()
        {
            return (None, None);
        }
        // T-478 (B-99): until the icon font is live (the pass after `load_icons` added it, which
        // asked for that pass), a row is laid out with word faces (pause 50 px) and again a pass
        // later with icons (29 px), so a click aimed at the first layout lands on a neighbour; the
        // row waits that one pass and is laid out once
        if cfg!(feature = "chrome-icons") && !icons {
            return (None, None);
        }
        if !listed {
            ctx.request_repaint_after(left);
        }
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
        // T-369 (D-394): a bare tile's core has no uosc column to keep clear; a view tile's video
        // plays in its view's own core, uosc's where the folder has it
        let uosc = view.is_some() || self.tiles_cfg.ui == TileUi::Uosc;
        let inset = if video && uosc {
            BESIDE_UOSC
        } else {
            BESIDE_EDGE
        };
        let mut all: Vec<TileButton> = (0..ctls.len().min(usize::from(u8::MAX)))
            .map(|k| TileButton::Ctl(k as u8))
            .collect();
        all.extend(tile_buttons(view.is_some(), video, t.tiles.len()));
        let kept: Vec<bool> = ctls.iter().map(|c| c.keep).collect();
        let item = |b: &TileButton| -> MoreItem {
            match b {
                TileButton::Ctl(k) => {
                    let c = &ctls[usize::from(*k)];
                    MoreItem {
                        name: format!("ctl:{}", c.id),
                        face: c.face(icons, style::BODY),
                        label: c.label.clone(),
                        off: c.off,
                    }
                }
                _ => {
                    let (icon, short, words) = b.faces(playing, picture);
                    MoreItem {
                        name: b.name().to_string(),
                        face: chrome::face(icon, short, icons, style::BODY),
                        label: words.to_string(),
                        off: false,
                    }
                }
            }
        };
        // T-406: each button as wide as its face draws (a square for an icon; a build without
        // `chrome-icons` shows words, wider), so the row fits its tile and its more button stays in it
        let pad = 2.0 * ui.spacing().button_padding.x;
        let widths: Vec<(TileButton, f32)> = all
            .iter()
            .copied()
            .chain([TileButton::More])
            .map(|b| {
                let face = egui::WidgetText::from(item(&b).face).into_galley(
                    ui,
                    Some(egui::TextWrapMode::Extend),
                    f32::INFINITY,
                    egui::TextStyle::Button,
                );
                (b, (face.size().x + pad).max(side) + style::STEP)
            })
            .collect();
        let wide = |b: &TileButton| {
            widths
                .iter()
                .find(|(x, _)| x == b)
                .map_or(side + style::STEP, |(_, w)| *w)
        };
        let room = (r.width() - inset - BESIDE_EDGE).max(0.0);
        let (row, hidden) = fitted_in(&all, &kept, room, wide);
        let width: f32 = row.iter().map(wide).sum();
        let rect = egui::Rect::from_min_size(
            egui::pos2(r.max.x - inset - width, r.min.y + BESIDE_EDGE),
            egui::vec2(width, side),
        );
        // laid out from the row's right end leftwards, each button as wide as `wide` measured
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
            let MoreItem {
                name,
                face,
                label: words,
                off,
            } = item(b);
            // T-402 (D-382): a button its controller greyed draws grey and takes no click
            let resp = strip
                .add_enabled(
                    !off,
                    egui::Button::new(face).min_size(egui::vec2(side, side)),
                )
                .on_hover_text(words.as_str())
                .on_disabled_hover_text(words.as_str());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !off, &words));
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
        let ppp = ctx.pixels_per_point();
        // the more button opens or closes the list; a line clicked runs its button (T-390, D-374)
        let mut listed = listed;
        if picked == Some(TileButton::More) {
            picked = None;
            listed = !listed;
            if verbose {
                println!(
                    "blik: tile {n} more {}",
                    if listed { "open" } else { "closed" }
                );
            }
        }
        let mut list_line = None;
        let mut list_rect = None;
        if listed {
            let anchor = placed
                .iter()
                .find(|(name, _)| name == "more")
                .map_or(rect, |(_, b)| *b);
            let items: Vec<MoreItem> = hidden.iter().map(item).collect();
            let drawn = more::draw(
                ctx,
                ("tile", n),
                anchor.left_bottom() + egui::vec2(0.0, style::STEP),
                egui::Align2::LEFT_TOP,
                anchor,
                &items,
            );
            if let Some(k) = drawn.picked {
                if verbose {
                    println!("blik: tile {n} button {} (more)", items[k].name);
                }
                picked = hidden.get(k).copied();
                listed = false;
            } else if drawn.outside {
                listed = false;
                if verbose {
                    println!("blik: tile {n} more closed");
                }
            }
            list_rect = listed.then_some(drawn.rect);
            list_line = listed.then(|| more::lines_text(&drawn.lines, ppp));
        }
        if let Some(t) = self.video_tiles.as_mut() {
            t.more = listed.then_some(MoreOpen {
                at: MoreAt::Tile(n),
                rect: list_rect,
            });
        }
        if verbose {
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
            let mut line = format!("blik: tile {n} buttons {}", line.join("; "));
            // T-402: the controller's buttons greyed on this tile, row and list alike
            let off: Vec<String> = ctls
                .iter()
                .filter(|c| c.off)
                .map(|c| format!("ctl:{}", c.id))
                .collect();
            if !off.is_empty() {
                line.push_str(&format!("\nblik: tile {n} off {}", off.join(",")));
            }
            if !hidden.is_empty() {
                let names: Vec<String> = hidden.iter().map(|b| item(b).name).collect();
                line.push_str(&format!("\nblik: tile {n} hidden {}", names.join(",")));
            }
            if let Some(l) = list_line {
                line.push_str(&format!("\nblik: tile {n} list {l}"));
            }
            if let Some(t) = self.video_tiles.as_mut() {
                if t.row_logged.as_deref() != Some(line.as_str()) {
                    println!("{line}");
                    t.row_logged = Some(line);
                }
            }
        }
        // the list's presses are the row's too
        let rect = list_rect.map_or(rect, |l| rect.union(l));
        (Some(rect), picked)
    }

    /// The tiles' `blik-tile` words (T-369, D-394): each a button of a tile's uosc controls line, run
    /// as the row's button. True when the cores sent any (the frame ends there, as after a row
    /// click). A word naming no button is said on stderr; a word whose tile closed meanwhile is
    /// dropped.
    pub(crate) fn tile_uosc_words(&mut self, ctx: &egui::Context) -> bool {
        let verbose = self.verbose;
        let Some(t) = self.video_tiles.as_ref() else {
            return false;
        };
        let heard: Vec<(usize, String)> = t
            .tiles
            .iter()
            .filter_map(|tile| tile.video.as_ref().map(|v| (tile.n, v.take_tile_words())))
            .flat_map(|(n, words)| words.into_iter().map(move |w| (n, w)))
            .collect();
        if heard.is_empty() {
            return false;
        }
        for (n, word) in heard {
            let Some(b) = TileButton::from_name(&word) else {
                eprintln!("blik: tile {n}: no tile button is named {word:?} (blik-tile)");
                continue;
            };
            let Some(i) = self
                .video_tiles
                .as_ref()
                .and_then(|t| t.tiles.iter().position(|x| x.n == n))
            else {
                continue;
            };
            if verbose {
                println!("blik: tile {n} word {word}");
            }
            self.tile_button(i, b, ctx);
        }
        ctx.request_repaint();
        true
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
                | TileButton::Close
                | TileButton::More => {}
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
    fn a_word_names_the_button_whose_name_it_is() {
        for b in tile_buttons(true, true, 2) {
            assert_eq!(TileButton::from_name(b.name()), Some(b));
        }
        for other in ["ctl", "more", "", "Pause", "fill"] {
            assert_eq!(TileButton::from_name(other), None, "{other}");
        }
    }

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
    fn a_narrow_tile_keeps_blik_first_then_the_controllers_in_add_order_and_lists_the_rest() {
        let blik = tile_buttons(false, true, 2);
        let mut all = vec![Ctl(0), Ctl(1), Ctl(2)];
        all.extend(blik.clone());
        // 13 buttons: all fit, no more button
        assert_eq!(fitted(all.clone(), 13, &[]), (all.clone(), vec![]));
        // one short: the more button takes a place, the first-added Ctl(0) stays, the rest listed
        let mut row = vec![More, Ctl(0)];
        row.extend(blik.clone());
        assert_eq!(fitted(all.clone(), 12, &[]), (row, vec![Ctl(1), Ctl(2)]));
        // room for blik's ten and the more button only: every controller's button listed
        let mut row = vec![More];
        row.extend(blik.clone());
        assert_eq!(fitted(all, 11, &[]), (row, vec![Ctl(0), Ctl(1), Ctl(2)]));
    }

    /// T-406: squares fit as many as `fitted`'s count; wider faces (a build without `chrome-icons`) fit
    /// fewer, the row never wider than its room, the more button in it.
    #[test]
    fn a_row_fits_by_the_width_its_faces_draw() {
        let blik = tile_buttons(false, true, 2);
        let mut all = vec![Ctl(0), Ctl(1), Ctl(2)];
        all.extend(blik.clone());
        let square = |_: &TileButton| 32.0;
        // 12 squares of room: the count-based fit of 12 places
        assert_eq!(
            fitted_in(&all, &[], 12.0 * 32.0, square),
            fitted(all.clone(), 12, &[])
        );
        // words twice as wide: half the places, all inside the room, the more button first
        let words = |_: &TileButton| 64.0;
        let (row, hidden) = fitted_in(&all, &[], 12.0 * 32.0, words);
        assert_eq!(row.len(), 6);
        assert_eq!(row.first(), Some(&More));
        assert!(row.iter().map(words).sum::<f32>() <= 12.0 * 32.0);
        assert_eq!(row.len() + hidden.len(), all.len() + 1);
        // no room at all: the zero-place fit, as before
        assert_eq!(
            fitted_in(&all, &[], 0.0, words),
            fitted(all.clone(), 0, &[])
        );
    }

    #[test]
    fn a_narrow_tile_lists_grid_info_big_then_previous_and_next_keeping_maximize_and_close() {
        let all = tile_buttons(true, true, 2);
        assert_eq!(fitted(all.clone(), 11, &[]), (all.clone(), vec![]));
        // 8 places: the more button and 7 of blik's
        assert_eq!(
            fitted(all.clone(), 8, &[]),
            (
                vec![More, Back, Pause, Forward, Next, Sound, Maximize, Close],
                vec![Grid, Prev, Info, Big]
            )
        );
        assert_eq!(
            fitted(all.clone(), 5, &[]),
            (
                vec![More, Pause, Sound, Maximize, Close],
                vec![Grid, Prev, Back, Forward, Next, Info, Big]
            )
        );
        // maximize and close stay, whatever the room
        assert_eq!(fitted(all, 1, &[]).0, vec![More, Maximize, Close]);
    }

    #[test]
    fn kept_buttons_stay_after_blik_s_own_go_and_leave_last_added_first() {
        // a media library organizer's n (0) and info (1) kept, a marker (2) not; a picture view tile's row of blik's
        let blik = tile_buttons(true, false, 2);
        let kept = [true, true, false];
        let mut all = vec![Ctl(0), Ctl(1), Ctl(2)];
        all.extend(blik.clone());
        // all fit: the kept ones first, in add order
        let mut row = vec![Ctl(0), Ctl(1), Ctl(2)];
        row.extend(blik.clone());
        assert_eq!(fitted(all.clone(), 11, &kept), (row, vec![]));
        // 6 places: more, the two kept, then blik's maximize, close and pause (dropped last)
        assert_eq!(
            fitted(all.clone(), 6, &kept),
            (
                vec![More, Ctl(0), Ctl(1), Pause, Maximize, Close],
                vec![Ctl(2), Grid, Prev, Next, Info, Big]
            )
        );
        // 4 places: more, maximize, close and the first-added kept one; the later kept one listed
        assert_eq!(
            fitted(all.clone(), 4, &kept),
            (
                vec![More, Ctl(0), Maximize, Close],
                vec![Ctl(1), Ctl(2), Grid, Prev, Pause, Next, Info, Big]
            )
        );
    }
}
