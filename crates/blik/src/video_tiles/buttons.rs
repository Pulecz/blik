//! The buttons inside each tile (T-366, DESIGN 40.4, D-360): one row at the tile's top-right, drawn by
//! blik over its picture or video while the pointer is over the tile and has moved in the last 2 s.
//! A click focuses the tile and reaches no mpv; each button runs what its key does on that tile.

use std::time::{Duration, Instant};

use blik_core::config::{TileSound, TileUi};
use blik_core::Command;
use eframe::egui;

use crate::video_tiles::more::{self, MoreAt, MoreItem, MoreOpen};
use crate::video_tiles::{draw_answer, To};
use crate::{chrome, style, video, App};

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
    pub(crate) fn name(self) -> &'static str {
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
    pub(crate) fn faces(
        self,
        playing: bool,
        picture: bool,
    ) -> (&'static str, &'static str, &'static str) {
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

/// What a click on a tile's sound button does (T-488, D-406): it flips what its icon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SoundClick {
    /// The tile is heard or muted by its own mute: the click mutes or unmutes it, as `m` there.
    Toggle,
    /// `tile_sound = "focused"` and another tile has the sound: the click gives it to this tile
    /// (the focus moves) and clears this tile's own mute, so it is heard.
    Take,
}

/// `all`: `tile_sound = "all"`; `has_sound`: the tile has the focus, so the sound under "focused".
pub(crate) fn sound_click(all: bool, has_sound: bool) -> SoundClick {
    if all || has_sound {
        SoundClick::Toggle
    } else {
        SoundClick::Take
    }
}

/// The sound button's icon and words (T-488): the icon shows the tile's mute, the words what a
/// click does.
pub(crate) fn sound_face(click: SoundClick, muted: bool) -> (&'static str, &'static str) {
    let icon = if muted { "speaker-x" } else { "speaker-high" };
    let words = match (click, muted) {
        (SoundClick::Toggle, true) => "unmute (m)",
        (SoundClick::Toggle, false) => "mute (m)",
        (SoundClick::Take, _) => "sound here",
    };
    (icon, words)
}

/// The buttons a tile's top row shows, left to right (DESIGN 40.4): the grid only on a view tile, back /
/// forward and the sound only where a video plays, the big place and maximize only beside another
/// tile. A tile with its own strip (`strip`, T-479: a bare tile under `tile_ui = "blik"`) keeps
/// previous, back, pause, forward, next and the sound there, not here.
pub(crate) fn tile_buttons(view: bool, video: bool, tiles: usize, strip: bool) -> Vec<TileButton> {
    let mut out = Vec::new();
    if view {
        out.push(TileButton::Grid);
    }
    if !strip {
        out.push(TileButton::Prev);
        if video {
            out.push(TileButton::Back);
        }
        out.push(TileButton::Pause);
        if video {
            out.push(TileButton::Forward);
        }
        out.push(TileButton::Next);
    }
    out.push(TileButton::Info);
    if video && !strip {
        out.push(TileButton::Sound);
    }
    if tiles > 1 {
        out.extend([TileButton::Big, TileButton::Maximize]);
    }
    out.push(TileButton::Close);
    out
}

/// The strip's buttons left of its band on a tile `width` points wide (T-479, R2-3), and the ones it
/// sends to the top row's more list: back and forward under `style::TILE_NARROW`, previous and next too
/// when the band would be under `timeline::BAND_LEAST`; pause stays. Back and forward only where a
/// video plays (D-372); the sound icon sits right of the band (`timeline::layout`).
pub(crate) fn strip_buttons(video: bool, width: f32) -> (Vec<TileButton>, Vec<TileButton>) {
    use TileButton::{Back, Forward, Next, Pause, Prev};
    let mut shown = if video {
        vec![Prev, Back, Pause, Forward, Next]
    } else {
        vec![Prev, Pause, Next]
    };
    let mut gone = Vec::new();
    let band = |shown: &[TileButton]| {
        let icons = shown.len() + usize::from(video);
        width - style::TILE_STRIP * icons as f32
    };
    if video && width < style::TILE_NARROW {
        shown.retain(|b| !matches!(b, Back | Forward));
        gone.extend([Back, Forward]);
    }
    if band(&shown) < super::timeline::BAND_LEAST {
        shown.retain(|b| !matches!(b, Prev | Next));
        gone.splice(0..0, [Prev]);
        gone.push(Next);
    }
    (shown, gone)
}

/// How a tile button draws (T-472, PRESS-B): its resting fill (the row's plate; none on the strip's
/// bar), on the strip's dark bar (`bar`: a light icon, a 25 % white hover, whatever the theme), lit
/// (amber while its toggle is on: info's panel, a controller's `lit`), greyed (its controller turned
/// it off: grey, no click), its icon's own colour while it is none of these (T-445: a controller's
/// trash).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Look {
    pub(crate) rest: Option<egui::Color32>,
    pub(crate) bar: bool,
    pub(crate) lit: bool,
    pub(crate) off: bool,
    pub(crate) ink: Option<egui::Color32>,
}

/// A tile button at `rect` (T-472): amber with a dark icon and 1 pt smaller while held, amber while
/// lit, the resting fill otherwise (egui's hovered fill under the pointer); its words as the tooltip and
/// the screen reader's label. A greyed one senses the hover only.
pub(crate) fn glyph_button(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    id: egui::Id,
    face: egui::RichText,
    words: &str,
    look: Look,
) -> egui::Response {
    let sense = if look.off {
        egui::Sense::hover()
    } else {
        egui::Sense::click()
    };
    let resp = ui.interact(rect, id, sense);
    let held = !look.off && resp.is_pointer_button_down_on();
    let v = ui.visuals();
    let (fill, ink) = if look.off && look.bar {
        (look.rest, style::PROGRESS_MUTED)
    } else if look.off {
        (look.rest, v.weak_text_color())
    } else if held || look.lit {
        (Some(style::PRESS), style::PRESS_INK)
    } else if look.bar && resp.hovered() {
        (Some(style::BAND_PLAYED), style::OSD_TEXT)
    } else if look.bar {
        (look.rest, style::OSD_TEXT)
    } else if resp.hovered() {
        (
            Some(v.widgets.hovered.weak_bg_fill),
            look.ink.unwrap_or(v.widgets.hovered.fg_stroke.color),
        )
    } else {
        (
            look.rest,
            look.ink.unwrap_or(v.widgets.inactive.fg_stroke.color),
        )
    };
    let radius = v.widgets.inactive.corner_radius;
    // held: a point smaller (the canvas's 0.93 of 28)
    let shape = if held { rect.shrink(1.0) } else { rect };
    if ui.is_rect_visible(rect) {
        if let Some(f) = fill {
            ui.painter().rect_filled(shape, radius, f);
        }
        let galley = egui::WidgetText::from(face).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Button,
        );
        let at = shape.center() - galley.size() / 2.0;
        ui.painter().galley(at, galley, ink);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, !look.off, look.lit, words));
    resp.on_hover_text(words)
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
/// `more`: the row shows its more button whatever fits (T-479: the strip sent buttons to its list).
pub(crate) fn fitted_in(
    all: &[TileButton],
    kept: &[bool],
    room: f32,
    wide: impl Fn(&TileButton) -> f32,
    more: bool,
) -> (Vec<TileButton>, Vec<TileButton>) {
    (0..=all.len() + usize::from(more))
        .rev()
        .map(|places| fitted_more(all.to_vec(), places, kept, more))
        .find(|(row, _)| row.iter().map(&wide).sum::<f32>() <= room)
        .unwrap_or_else(|| fitted_more(all.to_vec(), 0, kept, more))
}

/// `fitted_more` with no more button forced (the tests' form).
#[cfg(test)]
pub(crate) fn fitted(
    row: Vec<TileButton>,
    fits: usize,
    kept: &[bool],
) -> (Vec<TileButton>, Vec<TileButton>) {
    fitted_more(row, fits, kept, false)
}

/// `fitted`, with the more button shown even when every button fits (`more`).
pub(crate) fn fitted_more(
    row: Vec<TileButton>,
    fits: usize,
    kept: &[bool],
    more: bool,
) -> (Vec<TileButton>, Vec<TileButton>) {
    let is_kept = |b: &TileButton| matches!(b, TileButton::Ctl(k) if kept.get(usize::from(*k)) == Some(&true));
    let (ctls, mut blik): (Vec<TileButton>, Vec<TileButton>) = row
        .into_iter()
        .partition(|b| matches!(b, TileButton::Ctl(_)));
    let (mut keep, others): (Vec<TileButton>, Vec<TileButton>) =
        ctls.iter().copied().partition(|b| is_kept(b));
    if !more && ctls.len() + blik.len() <= fits {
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
        // T-488: the sound button's icon follows the tile's mute, its words what a click does
        let muted = match view {
            Some(v) => v
                .video
                .as_ref()
                .filter(|_| v.video_shown().is_some())
                .and_then(video::Video::muted),
            None => tile.video.as_ref().and_then(video::Video::muted),
        } == Some(true);
        let (sound_icon, sound_words) = sound_face(
            sound_click(self.tiles_cfg.sound == TileSound::All, t.focus == i),
            muted,
        );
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
        // T-479 (D-403): a bare tile under `tile_ui = "blik"` has its own strip; the strip's buttons it
        // has no room for wait in this row's more list
        let strip = view.is_none() && self.tiles_cfg.ui == TileUi::Blik && video;
        let strip_gone = if strip {
            strip_buttons(video, r.width()).1
        } else {
            Vec::new()
        };
        all.extend(tile_buttons(view.is_some(), video, t.tiles.len(), strip));
        // T-472: info lit while its panel shows (a bare tile's is the window's, on the focused tile)
        let info_lit = match view {
            Some(v) => v.show_info,
            None => self.show_info && t.focus == i,
        };
        let kept: Vec<bool> = ctls.iter().map(|c| c.keep).collect();
        let alert = style::alert(&self.palette);
        let item = |b: &TileButton| -> MoreItem {
            match b {
                TileButton::Ctl(k) => {
                    let c = &ctls[usize::from(*k)];
                    MoreItem {
                        name: format!("ctl:{}", c.id),
                        face: c.face(icons, style::BODY),
                        label: c.label.clone(),
                        ink: c.ink(alert),
                        off: c.off,
                    }
                }
                _ => {
                    let (icon, short, words) = match b {
                        TileButton::Sound => (sound_icon, "sound", sound_words),
                        _ => b.faces(playing, picture),
                    };
                    MoreItem {
                        name: b.name().to_string(),
                        face: chrome::face(icon, short, icons, style::BODY),
                        label: words.to_string(),
                        ink: None,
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
        let (row, mut hidden) = fitted_in(&all, &kept, room, wide, !strip_gone.is_empty());
        hidden.extend(strip_gone);
        let width: f32 = row.iter().map(wide).sum();
        let rect = egui::Rect::from_min_size(
            egui::pos2(r.max.x - inset - width, r.min.y + BESIDE_EDGE),
            egui::vec2(width, side),
        );
        // laid out from the row's left end, each button as wide as `wide` measured less its gap, the
        // places egui's right-to-left row gave them before T-472
        let mut row_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .id_salt(("blik-tile-row", n)),
        );
        row_ui.set_clip_rect(r);
        let rest = Some(row_ui.visuals().widgets.inactive.weak_bg_fill);
        let mut picked = None;
        let mut placed = Vec::new();
        let mut x = rect.min.x + style::STEP;
        for b in &row {
            let MoreItem {
                name,
                face,
                label: words,
                ink,
                off,
            } = item(b);
            let w = wide(b) - style::STEP;
            let at = egui::Rect::from_min_size(egui::pos2(x, rect.min.y), egui::vec2(w, side));
            x += w + style::STEP;
            // T-402 (D-382): a button its controller greyed draws grey and takes no click
            let lit = match b {
                TileButton::Info => info_lit,
                TileButton::Ctl(k) => ctls[usize::from(*k)].lit,
                _ => false,
            };
            let id = egui::Id::unique("blik-tile-row").with((n, name.as_str()));
            let look = Look {
                rest,
                bar: false,
                lit,
                off,
                ink,
            };
            let resp = glyph_button(&mut row_ui, at, id, face, &words, look);
            if resp.clicked() {
                picked = Some(*b);
            }
            placed.push((name, resp.rect));
        }
        // T-481 (D-404): a controller button's ring while it waits, its answer's plate under it
        if let Some(answers) = self.tile_answers(i).filter(|a| !a.idle()) {
            let now = Instant::now();
            let painter = ui.painter().with_clip_rect(r);
            for (b, (_, at)) in row.iter().zip(&placed) {
                if let TileButton::Ctl(k) = b {
                    let id = &ctls[usize::from(*k)].id;
                    let plate = answers.plate(id, now);
                    draw_answer(&painter, *at, answers.ring(id, now), plate, r, false);
                }
            }
        }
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
            // T-472, T-481: the buttons drawn lit, row and list alike (info's panel, `lit`)
            let lit: Vec<String> = (info_lit && all.contains(&TileButton::Info))
                .then(|| "info".to_string())
                .into_iter()
                // D-404: grey over lit
                .chain(
                    ctls.iter()
                        .filter(|c| c.lit && !c.off)
                        .map(|c| format!("ctl:{}", c.id)),
                )
                .collect();
            if !lit.is_empty() {
                line.push_str(&format!("\nblik: tile {n} lit {}", lit.join(",")));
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
        // T-488 (D-406): the sound button flips what its icon shows, so what it does depends on
        // whether the tile had the sound before this click moved the focus
        let take = sound_click(sound_all, t.focus == i) == SoundClick::Take;
        // under --verbose: what the sound button did (`take`, or `mute` / `unmute` by the core's mute
        // before the click)
        let say_sound = |v: Option<&video::Video>| {
            if verbose {
                let what = match v.and_then(video::Video::muted) {
                    _ if take => "take",
                    Some(true) => "unmute",
                    _ => "mute",
                };
                println!("blik: tile {n} sound button {what}");
            }
        };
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
                // the focus (moved above) gives it the sound; heard even if it was muted on its own
                TileButton::Sound if take => {
                    say_sound(None);
                    view.tile_own_mute.hear();
                }
                TileButton::Sound => {
                    if let Some(v) = view.video.as_ref().filter(|_| view.video_shown().is_some()) {
                        say_sound(Some(v));
                        v.command_soon(&["cycle", "mute"]);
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
                TileButton::Sound if take => {
                    say_sound(None);
                    tile.own_mute.hear();
                }
                TileButton::Sound => {
                    say_sound(Some(v));
                    v.command_soon(&["cycle", "mute"]);
                }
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
#[allow(clippy::disallowed_methods)] // colours to compare against
mod tests {
    use super::*;
    use TileButton::*;

    #[test]
    fn the_sound_button_mutes_the_tile_that_has_the_sound_and_gives_it_to_another() {
        // T-488 (D-406): "focused" (all = false): the focused tile toggles, another takes it
        assert_eq!(sound_click(false, true), SoundClick::Toggle);
        assert_eq!(sound_click(false, false), SoundClick::Take);
        // "all": every tile toggles its own
        assert_eq!(sound_click(true, false), SoundClick::Toggle);
        assert_eq!(sound_click(true, true), SoundClick::Toggle);
        assert_eq!(
            sound_face(SoundClick::Toggle, false),
            ("speaker-high", "mute (m)")
        );
        assert_eq!(
            sound_face(SoundClick::Toggle, true),
            ("speaker-x", "unmute (m)")
        );
        assert_eq!(
            sound_face(SoundClick::Take, true),
            ("speaker-x", "sound here")
        );
        // a tile that takes the sound by its button is heard, its own mute cleared
        let mut own = crate::video::OwnMute::default();
        own.take(Some(true));
        assert!(own.set(true), "its own mute holds with the sound");
        own.hear();
        assert!(!own.set(true), "heard once the button gave it the sound");
        assert!(own.set(false), "muted again without the sound");
    }

    fn rect_fills(shape: &egui::Shape, out: &mut Vec<egui::Color32>) {
        match shape {
            egui::Shape::Rect(r) => out.push(r.fill),
            egui::Shape::Vec(v) => v.iter().for_each(|s| rect_fills(s, out)),
            _ => {}
        }
    }

    // T-472 (PRESS-B, D-403): a held button draws amber, a lit one amber at rest, the rest not
    #[test]
    fn a_held_button_turns_amber_and_a_lit_one_stays_amber() {
        let ctx = egui::Context::default();
        let rect = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(28.0, 28.0));
        let id = egui::Id::unique("blik-press-test");
        let grey = egui::Color32::from_gray(43);
        let pass = |events: Vec<egui::Event>, look: Look| -> Vec<egui::Color32> {
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                glyph_button(ui, rect, id, egui::RichText::new("x"), "x", look);
            });
            out.textures_delta.clear();
            let mut fills = Vec::new();
            for s in &out.shapes {
                rect_fills(&s.shape, &mut fills);
            }
            fills
        };
        let rest = Look {
            rest: Some(grey),
            bar: false,
            lit: false,
            off: false,
            ink: None,
        };
        let away = vec![egui::Event::PointerMoved(egui::pos2(300.0, 300.0))];
        let at = rect.center();
        let fills = pass(away.clone(), rest);
        assert!(fills.contains(&grey) && !fills.contains(&style::PRESS));
        // the pointer on it, then the press held (egui hit-tests a press against the pass before)
        pass(vec![egui::Event::PointerMoved(at)], rest);
        let press = egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        };
        let pressed = pass(vec![press], rest);
        let held = pass(vec![], rest);
        assert!(pressed.contains(&style::PRESS) || held.contains(&style::PRESS));
        assert!(held.contains(&style::PRESS), "{held:?}");
        let release = egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        };
        pass(vec![release], rest);
        let fills = pass(away.clone(), rest);
        assert!(!fills.contains(&style::PRESS));
        // lit: amber with the pointer away; greyed: never, lit or not (D-404: grey over lit)
        let lit = Look { lit: true, ..rest };
        assert!(pass(away.clone(), lit).contains(&style::PRESS));
        let off = Look { off: true, ..lit };
        assert!(!pass(away, off).contains(&style::PRESS));
    }

    #[test]
    fn a_word_names_the_button_whose_name_it_is() {
        for b in tile_buttons(true, true, 2, false) {
            assert_eq!(TileButton::from_name(b.name()), Some(b));
        }
        for other in ["ctl", "more", "", "Pause", "fill"] {
            assert_eq!(TileButton::from_name(other), None, "{other}");
        }
    }

    #[test]
    fn a_tile_shows_the_buttons_its_kind_has() {
        assert_eq!(
            tile_buttons(false, true, 3, false),
            vec![Prev, Back, Pause, Forward, Next, Info, Sound, Big, Maximize, Close]
        );
        assert_eq!(
            tile_buttons(true, false, 2, false),
            vec![Grid, Prev, Pause, Next, Info, Big, Maximize, Close]
        );
        assert_eq!(
            tile_buttons(false, true, 1, false),
            vec![Prev, Back, Pause, Forward, Next, Info, Sound, Close]
        );
        // T-479 (D-403): a tile with its own strip keeps the playing buttons and the sound there
        assert_eq!(
            tile_buttons(false, true, 3, true),
            vec![Info, Big, Maximize, Close]
        );
    }

    // T-479: the buttons the strip sent away show the more button even when the row has room
    #[test]
    fn a_row_with_buttons_from_the_strip_shows_its_more_button() {
        let all = tile_buttons(false, true, 2, true);
        let square = |_: &TileButton| 32.0;
        assert_eq!(
            fitted_in(&all, &[], 12.0 * 32.0, square, true),
            (vec![More, Info, Big, Maximize, Close], vec![])
        );
        assert_eq!(
            fitted_in(&all, &[], 12.0 * 32.0, square, false),
            (all.clone(), vec![])
        );
    }

    #[test]
    fn a_narrow_tile_keeps_blik_first_then_the_controllers_in_add_order_and_lists_the_rest() {
        let blik = tile_buttons(false, true, 2, false);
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
        let blik = tile_buttons(false, true, 2, false);
        let mut all = vec![Ctl(0), Ctl(1), Ctl(2)];
        all.extend(blik.clone());
        let square = |_: &TileButton| 32.0;
        // 12 squares of room: the count-based fit of 12 places
        assert_eq!(
            fitted_in(&all, &[], 12.0 * 32.0, square, false),
            fitted(all.clone(), 12, &[])
        );
        // words twice as wide: half the places, all inside the room, the more button first
        let words = |_: &TileButton| 64.0;
        let (row, hidden) = fitted_in(&all, &[], 12.0 * 32.0, words, false);
        assert_eq!(row.len(), 6);
        assert_eq!(row.first(), Some(&More));
        assert!(row.iter().map(words).sum::<f32>() <= 12.0 * 32.0);
        assert_eq!(row.len() + hidden.len(), all.len() + 1);
        // no room at all: the zero-place fit, as before
        assert_eq!(
            fitted_in(&all, &[], 0.0, words, false),
            fitted(all.clone(), 0, &[])
        );
    }

    #[test]
    fn a_narrow_tile_lists_grid_info_big_then_previous_and_next_keeping_maximize_and_close() {
        let all = tile_buttons(true, true, 2, false);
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
        let blik = tile_buttons(true, false, 2, false);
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
