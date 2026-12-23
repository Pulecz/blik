//! A controller's own buttons (T-367, DESIGN 40.5, D-361) and the tiles' order on the window's socket
//! (D-362). A controller adds a button with `["blik", "button_add", ID, PLACE, ICON, LABEL,
//! MESSAGE]`; a click sends MESSAGE's words back as mpv's `client-message` event: a bar button's on
//! the window's socket, a tile button's on that tile's own socket, where it already reads its key
//! bindings' `script-message`.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use blik_core::tiles::ButtonPlace;
use eframe::egui;

use crate::App;

/// A controller's button as blik keeps it: where it sits, its face and its message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ctl {
    pub(crate) id: String,
    /// The bar, or the tiles' rows (every tile, or only those showing a video / a picture, D-373).
    pub(crate) place: ButtonPlace,
    pub(crate) icon: char,
    pub(crate) label: String,
    pub(crate) message: Vec<String>,
    /// Stays in a tile's row on any width (`keep`, D-377).
    pub(crate) keep: bool,
    /// Greyed on the tile it is drawn for (`button_state ID off`, T-402, D-382); set by `tile_ctls`.
    pub(crate) off: bool,
    /// Amber on the tile it is drawn for (`button_state ID lit`, T-481, D-404); set by `tile_ctls`.
    pub(crate) lit: bool,
    /// A slow button's wait for its answer (`slow` / `slow=N`, D-404); None: an instant or plain one.
    pub(crate) slow: Option<Duration>,
}

/// Phosphor's trash and trash-simple: a controller's button that shows one takes something away.
const TRASH_ICONS: [char; 2] = ['\u{e4a6}', '\u{e4a8}'];

impl Ctl {
    /// Its ink when it shows the trash icon: the alert colour (T-445), as blik's own trash.
    pub(crate) fn ink(&self, alert: egui::Color32) -> Option<egui::Color32> {
        TRASH_ICONS.contains(&self.icon).then_some(alert)
    }

    /// On the bar; else in the tiles' rows.
    pub(crate) fn bar(&self) -> bool {
        self.place == ButtonPlace::Bar
    }

    /// Its face: the icon in blik's Phosphor font, or the label's first word in a build without it.
    pub(crate) fn face(&self, icons: bool, size: f32) -> egui::RichText {
        if icons {
            egui::RichText::new(self.icon.to_string())
                .size(size)
                .family(egui::FontFamily::Name(crate::chrome::ICON_FAMILY.into()))
        } else {
            egui::RichText::new(self.label.split_whitespace().next().unwrap_or("?"))
        }
    }
}

/// How long an answer's plate shows (D-404): 1.5 s, a `fail` one and "no answer" 3 s (R2-6).
#[cfg(any(feature = "ipc", test))]
pub(crate) const PLATE_FOR: Duration = Duration::from_millis(1500);
pub(crate) const FAIL_FOR: Duration = Duration::from_secs(3);
/// The words of a slow button's plate when its wait ran out.
pub(crate) const NO_ANSWER: &str = "no answer";
/// A ring's turn (40.11): a quarter more each second, again from a quarter every 4 s.
const RING_TURN: u64 = 4;

/// A plate under a controller's button: its text, the warning look, until when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plate {
    pub(crate) text: String,
    pub(crate) fail: bool,
    pub(crate) until: Instant,
}

/// A controller's answers on one list's buttons (T-481, D-404): a tile's (its own socket's and the
/// window's tile buttons on it) or the bar's. The rings running and the plates showing by ID, and
/// the lit IDs.
#[derive(Debug, Default)]
pub(crate) struct Answers {
    /// ID: when its ring started and how long it waits for `button_done`.
    rings: BTreeMap<String, (Instant, Duration)>,
    plates: BTreeMap<String, Plate>,
    pub(crate) lit: BTreeSet<String>,
}

/// How many quarters of a ring are drawn `ran` after its start: 1 in its first second, 4 in its
/// fourth, 1 again in its fifth.
pub(crate) fn ring_quarters(ran: Duration) -> u8 {
    (ran.as_secs() % RING_TURN + 1) as u8
}

impl Answers {
    /// Whether button ID's ring runs.
    pub(crate) fn ringing(&self, id: &str) -> bool {
        self.rings.contains_key(id)
    }

    /// Button ID's ring as quarters drawn at `now`, None when none runs.
    pub(crate) fn ring(&self, id: &str, now: Instant) -> Option<u8> {
        self.rings
            .get(id)
            .map(|(at, _)| ring_quarters(now.saturating_duration_since(*at)))
    }

    /// Button ID's plate showing at `now`.
    pub(crate) fn plate(&self, id: &str, now: Instant) -> Option<&Plate> {
        self.plates.get(id).filter(|p| p.until > now)
    }

    /// A click on a slow button: its ring starts (its plate goes).
    pub(crate) fn start(&mut self, id: &str, wait: Duration, now: Instant) {
        self.plates.remove(id);
        self.rings.insert(id.to_string(), (now, wait));
    }

    /// A menu opened for button ID (T-552): its ring ends without a plate, it starts again at the pick.
    #[cfg(feature = "ipc")]
    pub(crate) fn stop(&mut self, id: &str) {
        self.rings.remove(id);
        self.plates.remove(id);
    }

    /// `button_done ID TEXT [fail]`: its ring ends (true when one ran) and its plate shows, a late
    /// one in place of "no answer".
    #[cfg(any(feature = "ipc", test))]
    pub(crate) fn done(&mut self, id: &str, text: &str, fail: bool, now: Instant) -> bool {
        let rang = self.rings.remove(id).is_some();
        self.show(
            id,
            text,
            fail,
            now + if fail { FAIL_FOR } else { PLATE_FOR },
        );
        rang
    }

    /// Button ID's plate shows, alone: a plate is wider than its button, so two neighbours' lay over
    /// each other, and the newest answer is the true one. Rings stay.
    fn show(&mut self, id: &str, text: &str, fail: bool, until: Instant) {
        self.plates.clear();
        let text = text.to_string();
        self.plates
            .insert(id.to_string(), Plate { text, fail, until });
    }

    /// At `now`: the rings whose wait ran out end in the "no answer" plate (their IDs returned, for
    /// `--verbose`), the plates past their time go; and the next moment the drawing changes (a ring's
    /// next quarter, a plate's end), for the repaint.
    pub(crate) fn tick(&mut self, now: Instant) -> (Vec<String>, Option<Instant>) {
        let out: Vec<String> = self
            .rings
            .iter()
            .filter(|(_, (at, wait))| now.saturating_duration_since(*at) >= *wait)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &out {
            self.rings.remove(id);
            self.show(id, NO_ANSWER, true, now + FAIL_FOR);
        }
        self.plates.retain(|_, p| p.until > now);
        let next_quarter = self.rings.values().map(|(at, wait)| {
            let ran = now.saturating_duration_since(*at);
            let next = Duration::from_secs(ran.as_secs() + 1);
            (*at + next).min(*at + *wait)
        });
        let next = next_quarter
            .chain(self.plates.values().map(|p| p.until))
            .min();
        (out, next)
    }

    /// Whether nothing runs or shows (a list with nothing to draw).
    pub(crate) fn idle(&self) -> bool {
        self.rings.is_empty() && self.plates.is_empty()
    }
}

/// A controller button's ring and plate (T-481, 40.11) around and under its `rect`, on `painter`
/// (clipped to the tile or the window): the ring while it waits, `quarters` of it in amber over a
/// faint whole one; the answer's plate under the button, above it when `above` (a bottom bar) or
/// when there is no room under it, inside `room`.
pub(crate) fn draw_answer(
    painter: &egui::Painter,
    rect: egui::Rect,
    quarters: Option<u8>,
    plate: Option<&Plate>,
    room: egui::Rect,
    above: bool,
) {
    use crate::style;
    if let Some(q) = quarters {
        let c = rect.center();
        let r = rect.width().max(rect.height()) / 2.0 + style::RING_GAP;
        painter.circle_stroke(c, r, egui::Stroke::new(style::RING_W, style::RING_TRACK));
        let arc = egui::Stroke::new(style::RING_W, style::PRESS);
        if q >= 4 {
            painter.circle_stroke(c, r, arc);
        } else {
            // from the top, clockwise (y grows down), 8 segments a quarter
            let steps = usize::from(q) * 8;
            let sweep = f32::from(q) * std::f32::consts::FRAC_PI_2;
            let points: Vec<egui::Pos2> = (0..=steps)
                .map(|k| {
                    let a = -std::f32::consts::FRAC_PI_2 + sweep * k as f32 / steps as f32;
                    c + r * egui::vec2(a.cos(), a.sin())
                })
                .collect();
            painter.add(egui::Shape::line(points, arc));
        }
    }
    if let Some(p) = plate {
        let ink = if p.fail { style::NOTE } else { style::OSD_TEXT };
        let galley = painter.layout_no_wrap(p.text.clone(), style::prop(style::ANSWER_TEXT), ink);
        let size = galley.size() + 2.0 * super::PLATE_PAD;
        let x = (rect.center().x - size.x / 2.0)
            .clamp(room.min.x, (room.max.x - size.x).max(room.min.x));
        let under = rect.max.y + style::STEP;
        let y = if above || under + size.y > room.max.y {
            rect.min.y - style::STEP - size.y
        } else {
            under
        };
        let plate = egui::Rect::from_min_size(egui::pos2(x, y), size);
        painter.rect_filled(plate, 3.0, style::ANSWER_PLATE);
        painter.galley(plate.min + super::PLATE_PAD, galley, ink);
    }
}

/// Where a tile button's message goes.
pub(crate) enum To {
    /// The window's socket (a bar button).
    Window,
    /// Tile `i`'s own socket (a plain tile's, or a view tile's view's).
    Tile(usize),
}

#[cfg(feature = "ipc")]
impl super::Tile {
    /// One event line to every client of this tile's own socket (a view tile's is its view's).
    pub(super) fn send(&self, line: &str) {
        let st = match self.view.as_ref() {
            Some(v) => v.ipc.as_ref(),
            None => self.ipc.as_ref(),
        };
        if let Some(st) = st {
            st.server.broadcast(line);
        }
    }
}

impl App {
    /// The controller's buttons for tile `i`'s row, left to right: the window's (every tile with a
    /// socket of its own, since its message goes there), then the tile's own (a plain tile's socket,
    /// or a view tile's view); a `tile-video` / `tile-picture` one only on that kind (D-373).
    pub(crate) fn tile_ctls(&self, i: usize) -> Vec<Ctl> {
        let Some(tile) = self.video_tiles.as_ref().and_then(|t| t.tiles.get(i)) else {
            return Vec::new();
        };
        let video = self.tile_shows_video(i);
        let own: &[Ctl] = match tile.view.as_ref() {
            Some(v) => &v.ctl_buttons,
            None => &tile.ctl,
        };
        let window: &[Ctl] = if self.tile_socket(i).is_some() {
            &self.ctl_buttons
        } else {
            &[]
        };
        // T-402: the IDs this tile's socket greyed (a view tile's are its view's); T-481 the lit ones
        let (off, lit) = match tile.view.as_ref() {
            Some(v) => (&v.ctl_off, &v.ctl_answers.lit),
            None => (&tile.ctl_off, &tile.answers.lit),
        };
        window
            .iter()
            .chain(own)
            .filter(|b| b.place.in_tile(video))
            .map(|b| Ctl {
                off: off.contains(&b.id),
                lit: lit.contains(&b.id),
                ..b.clone()
            })
            .collect()
    }

    /// Tile `i`'s answers (T-481): a plain tile's own, a view tile's its view's.
    pub(crate) fn tile_answers(&self, i: usize) -> Option<&Answers> {
        let tile = self.video_tiles.as_ref()?.tiles.get(i)?;
        Some(match tile.view.as_ref() {
            Some(v) => &v.ctl_answers,
            None => &tile.answers,
        })
    }

    /// The answers a click `to` rings in, and what `--verbose` calls their place ("tile N", "tiles
    /// bar").
    pub(super) fn answers_to(&mut self, to: &To) -> Option<(&mut Answers, String)> {
        match *to {
            To::Window => Some((&mut self.ctl_answers, "tiles bar".to_string())),
            To::Tile(i) => {
                let tile = self.video_tiles.as_mut()?.tiles.get_mut(i)?;
                let place = format!("tile {}", tile.n);
                Some(match tile.view.as_mut() {
                    Some(v) => (&mut v.ctl_answers, place),
                    None => (&mut tile.answers, place),
                })
            }
        }
    }

    /// T-481: each list's rings past their wait end in "no answer", plates past their time go; a
    /// repaint is asked for the next change. Run once a frame of the tiles window.
    pub(crate) fn tick_answers(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let verbose = self.verbose;
        let mut next: Option<Instant> = None;
        let mut said = Vec::new();
        let mut one = |a: &mut Answers, place: String| {
            if a.idle() {
                return;
            }
            let (out, at) = a.tick(now);
            for id in out {
                said.push(format!("blik: {place} ring {id} timeout"));
                said.push(format!("blik: {place} plate {id} {NO_ANSWER} fail"));
            }
            next = match (next, at) {
                (Some(x), Some(y)) => Some(x.min(y)),
                (x, y) => x.or(y),
            };
        };
        one(&mut self.ctl_answers, "tiles bar".to_string());
        if let Some(t) = self.video_tiles.as_mut() {
            for tile in &mut t.tiles {
                let place = format!("tile {}", tile.n);
                match tile.view.as_mut() {
                    Some(v) => one(&mut v.ctl_answers, place),
                    None => one(&mut tile.answers, place),
                }
            }
        }
        if verbose {
            for s in said {
                println!("{s}");
            }
        }
        if let Some(at) = next {
            ctx.request_repaint_after(at.saturating_duration_since(now));
        }
    }

    /// Whether tile `i` shows a video now: a plain tile always (its core plays it), a view tile while
    /// its view shows one (a mixed list moves between pictures and videos).
    pub(crate) fn tile_shows_video(&self, i: usize) -> bool {
        let Some(tile) = self.video_tiles.as_ref().and_then(|t| t.tiles.get(i)) else {
            return false;
        };
        match tile.view.as_ref() {
            Some(v) => v.video_shown().is_some(),
            None => tile.video.is_some(),
        }
    }

    /// Tile `i`'s own socket path, if it has one.
    pub(crate) fn tile_socket(&self, i: usize) -> Option<std::path::PathBuf> {
        #[cfg(feature = "ipc")]
        {
            let tile = self.video_tiles.as_ref()?.tiles.get(i)?;
            let st = match tile.view.as_ref() {
                Some(v) => v.ipc.as_ref(),
                None => tile.ipc.as_ref(),
            }?;
            Some(st.server.path().to_path_buf())
        }
        #[cfg(not(feature = "ipc"))]
        {
            let _ = i;
            None
        }
    }

    /// A controller button's click: its message as mpv's `client-message` event on its socket; a
    /// slow one's ring starts (T-481, D-404).
    pub(crate) fn ctl_click(&mut self, to: To, b: &Ctl) {
        // T-402 (D-382): a greyed button sends nothing (its widget takes no click either)
        if b.off {
            if self.verbose {
                println!("blik: button ctl:{} is off", b.id);
            }
            return;
        }
        // D-404: one wait per button and tile; a click while it rings sends nothing
        let verbose = self.verbose;
        if let (Some(wait), Some((answers, place))) = (b.slow, self.answers_to(&to)) {
            if answers.ringing(&b.id) {
                if verbose {
                    println!("blik: {place} ring {} still waits", b.id);
                }
                return;
            }
            answers.start(&b.id, wait, Instant::now());
            if verbose {
                println!("blik: {place} ring {} start", b.id);
            }
        }
        if self.verbose {
            match to {
                To::Window => println!("blik: tiles bar click ctl:{}", b.id),
                To::Tile(i) => {
                    let n = self
                        .video_tiles
                        .as_ref()
                        .and_then(|t| t.tiles.get(i))
                        .map_or(0, |x| x.n);
                    println!("blik: tile {n} button ctl:{}", b.id);
                }
            }
        }
        #[cfg(feature = "ipc")]
        {
            let line = blik_core::ipc::event_client_message(&b.message);
            match to {
                To::Window => {
                    if let Some(st) = self.ipc.as_ref() {
                        st.server.broadcast(&line);
                    }
                }
                To::Tile(i) => {
                    if let Some(tile) = self.video_tiles.as_ref().and_then(|t| t.tiles.get(i)) {
                        tile.send(&line);
                    }
                }
            }
        }
    }
}

#[cfg(feature = "ipc")]
mod socket {
    use std::collections::BTreeSet;
    use std::time::Instant;

    use blik_core::ipc::{self as proto, ButtonPlace, ButtonSet, CtlButton, MAX_BUTTONS, MAX_KEPT};
    use eframe::egui;
    use serde_json::{json, Value};

    use super::{Answers, Ctl};
    use crate::ipc::Target;
    use crate::{App, Host};

    /// `button_add` into `list`: the same ID replaces its button, a new one past `MAX_BUTTONS` of its
    /// place, or a kept one past `MAX_KEPT` (D-377), is refused.
    fn put(list: &mut Vec<Ctl>, b: CtlButton) -> Result<(), String> {
        let bar = b.place == ButtonPlace::Bar;
        let ctl = Ctl {
            id: b.id,
            place: b.place,
            icon: b.icon,
            label: b.label,
            message: b.message,
            keep: b.keep,
            off: false,
            lit: false,
            slow: b.slow.map(|s| std::time::Duration::from_secs(u64::from(s))),
        };
        if ctl.keep && list.iter().filter(|x| x.keep && x.id != ctl.id).count() >= MAX_KEPT {
            return Err(format!("button_add: {MAX_KEPT} kept tile buttons already"));
        }
        if let Some(old) = list.iter_mut().find(|x| x.id == ctl.id) {
            *old = ctl;
            return Ok(());
        }
        if list.iter().filter(|x| x.bar() == bar).count() >= MAX_BUTTONS {
            return Err(format!(
                "button_add: {MAX_BUTTONS} {} buttons already",
                if bar { "bar" } else { "tile" }
            ));
        }
        list.push(ctl);
        Ok(())
    }

    impl App {
        /// The list a socket's buttons go to: the window's own (bar and every tile), a plain tile's,
        /// or a view tile's view's (its socket is the view's window socket). A tile's socket takes
        /// tile buttons only.
        fn ctl_list(&mut self, target: Target, bar: bool) -> Result<&mut Vec<Ctl>, String> {
            let tile_socket =
                matches!(target, Target::Tile(_)) || matches!(self.host, Host::Tile(_));
            if bar && tile_socket {
                return Err(
                    "button_add: a tile's socket adds tile buttons; the bar's go to the window's"
                        .to_string(),
                );
            }
            match target {
                Target::Window => Ok(&mut self.ctl_buttons),
                Target::Tile(n) => self
                    .video_tiles
                    .as_mut()
                    .and_then(|t| t.tiles.iter_mut().find(|x| x.n == n))
                    .map(|x| &mut x.ctl)
                    .ok_or_else(|| format!("button_add: no tile {n}")),
            }
        }

        /// `["blik", "button_add", ...]` (T-367): checked, then kept; a fault is "invalid parameter",
        /// its reason on stderr under `--verbose` (DESIGN 40.5).
        pub(crate) fn button_add(
            &mut self,
            target: Target,
            words: &[String],
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let icons = self.load_icons(ctx);
            let r = CtlButton::parse(words).and_then(|b| {
                // the carried font has the glyph (checked once it is live; until then the range)
                let font = egui::FontId::new(
                    crate::style::BODY,
                    egui::FontFamily::Name(crate::chrome::ICON_FAMILY.into()),
                );
                if icons && !ctx.fonts_mut(|f| f.has_glyph(&font, b.icon)) {
                    return Err(format!(
                        "button_add: icon U+{:04X} is not in blik's Phosphor font",
                        b.icon as u32
                    ));
                }
                let (id, place, keep, slow) = (b.id.clone(), b.place, b.keep, b.slow);
                put(self.ctl_list(target, place == ButtonPlace::Bar)?, b)?;
                Ok((id, place, keep, slow))
            });
            match r {
                Ok((id, place, keep, slow)) => {
                    if self.verbose {
                        let kept = if keep { ", keep" } else { "" };
                        let slow = slow.map_or_else(String::new, |s| format!(", slow={s}"));
                        println!("blik: button add {id} ({}{kept}{slow})", place.name());
                    }
                    ctx.request_repaint();
                    Ok(Value::Null)
                }
                Err(reason) => {
                    if self.verbose {
                        eprintln!("blik: {reason}");
                    }
                    // T-419 (D-390): the reason in the reply, after mpv's word a controller matches
                    Err(format!("{}: {reason}", proto::ERR_PARAM))
                }
            }
        }

        /// `["blik", "button_remove", ID]` (T-367): from the list this socket adds to.
        pub(crate) fn button_remove(
            &mut self,
            target: Target,
            id: &str,
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let verbose = self.verbose;
            let list = match self.ctl_list(target, false) {
                Ok(l) => l,
                Err(reason) => {
                    if verbose {
                        eprintln!("blik: {reason}");
                    }
                    return Err(proto::ERR_PARAM.to_string());
                }
            };
            let before = list.len();
            list.retain(|b| b.id != id);
            if list.len() == before {
                if verbose {
                    eprintln!("blik: button_remove: no button '{id}'");
                }
                return Err(proto::ERR_PARAM.to_string());
            }
            if verbose {
                println!("blik: button remove {id}");
            }
            ctx.request_repaint();
            Ok(Value::Null)
        }

        /// What a `button_state` / `button_done` (`cmd`) on `target` reaches for button ID (D-382,
        /// D-404): on a tile's own socket its tile's grey set and answers, ID one of its own or of the
        /// window's tile buttons; on a view tile's window socket the view's own; on the window's
        /// socket the bar's answers, ID a bar button (no grey set: the bar greys nothing). With the
        /// place `--verbose` names ("tile N", "tiles bar"). An ID no `button_add` made is refused.
        #[allow(clippy::type_complexity)]
        fn ctl_reach(
            &mut self,
            target: Target,
            id: &str,
            cmd: &str,
        ) -> Result<(Option<&mut BTreeSet<String>>, &mut Answers, String), String> {
            let outer: Vec<String> = self
                .ctl_buttons
                .iter()
                .filter(|b| !b.bar())
                .map(|b| b.id.clone())
                .collect();
            match (target, self.host) {
                (Target::Tile(n), _) => {
                    let t = self
                        .video_tiles
                        .as_mut()
                        .and_then(|t| t.tiles.iter_mut().find(|x| x.n == n))
                        .ok_or_else(|| format!("{cmd}: no tile {n}"))?;
                    if !outer.iter().any(|x| x == id) && !t.ctl.iter().any(|b| b.id == id) {
                        return Err(format!("{cmd}: no tile button '{id}'"));
                    }
                    Ok((Some(&mut t.ctl_off), &mut t.answers, format!("tile {n}")))
                }
                (Target::Window, Host::Tile(n)) => {
                    if !self.ctl_outer.iter().any(|x| x == id) && !outer.iter().any(|x| x == id) {
                        return Err(format!("{cmd}: no tile button '{id}'"));
                    }
                    Ok((
                        Some(&mut self.ctl_off),
                        &mut self.ctl_answers,
                        format!("tile {n}"),
                    ))
                }
                (Target::Window, Host::Window) => {
                    if !self.ctl_buttons.iter().any(|b| b.id == id && b.bar()) {
                        return Err(format!(
                            "{cmd}: no bar button '{id}'; a tile button's go to its tile's socket"
                        ));
                    }
                    Ok((None, &mut self.ctl_answers, "tiles bar".to_string()))
                }
            }
        }

        /// `["blik", "button_state", ID, "off" | "on" | "lit" | "unlit"]` (T-402, D-382; T-481,
        /// D-404): on a tile's own socket, that tile's button ID greyed or given back, lit or unlit;
        /// on the window's socket a bar button lit or unlit (the bar greys nothing).
        pub(crate) fn button_state(
            &mut self,
            target: Target,
            id: &str,
            state: ButtonSet,
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let verbose = self.verbose;
            let r = self
                .ctl_reach(target, id, "button_state")
                .and_then(|(off, answers, place)| {
                    let lit = &mut answers.lit;
                    match state {
                        ButtonSet::On | ButtonSet::Off => {
                            let off = off.ok_or_else(|| {
                                "button_state: off / on grey a tile button; the bar's light only"
                                    .to_string()
                            })?;
                            if state == ButtonSet::On {
                                off.remove(id);
                            } else {
                                off.insert(id.to_string());
                            }
                            return Ok(None);
                        }
                        ButtonSet::Lit => lit.insert(id.to_string()),
                        ButtonSet::Unlit => lit.remove(id),
                    };
                    // a tile's lit buttons are said with its row's line, as drawn; the bar's here
                    if place != "tiles bar" {
                        return Ok(None);
                    }
                    let ids: Vec<String> = lit.iter().map(|x| format!("ctl:{x}")).collect();
                    let ids = if ids.is_empty() {
                        "none".to_string()
                    } else {
                        ids.join(",")
                    };
                    Ok(Some(format!("blik: {place} lit {ids}")))
                });
            match r {
                Ok(lit_line) => {
                    if verbose {
                        println!("blik: button state {id} {}", state.name());
                        if let Some(l) = lit_line {
                            println!("{l}");
                        }
                    }
                    ctx.request_repaint();
                    Ok(Value::Null)
                }
                Err(reason) => {
                    if verbose {
                        eprintln!("blik: {reason}");
                    }
                    // D-390: the reason after mpv's word a controller matches
                    Err(format!("{}: {reason}", proto::ERR_PARAM))
                }
            }
        }

        /// `["blik", "button_done", ID, TEXT]` / `[..., "fail"]` (T-481, D-404): the controller's
        /// answer to a click of button ID, on the socket the click's message went to (as
        /// `button_state`'s): its ring ends, TEXT shows on a plate under it.
        pub(crate) fn button_done(
            &mut self,
            target: Target,
            id: &str,
            text: &str,
            fail: bool,
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let verbose = self.verbose;
            let r = self
                .ctl_reach(target, id, "button_done")
                .map(|(_, answers, place)| (answers.done(id, text, fail, Instant::now()), place));
            match r {
                Ok((rang, place)) => {
                    if verbose {
                        if rang {
                            println!("blik: {place} ring {id} done");
                        }
                        let f = if fail { " fail" } else { "" };
                        println!("blik: {place} plate {id} {text}{f}");
                    }
                    ctx.request_repaint();
                    Ok(Value::Null)
                }
                Err(reason) => {
                    if verbose {
                        eprintln!("blik: {reason}");
                    }
                    Err(format!("{}: {reason}", proto::ERR_PARAM))
                }
            }
        }

        /// `blik-tiles-order` (T-367, D-362): each tile's own socket path in place order, `""` for a
        /// tile without one; null without tiles.
        pub(crate) fn tiles_order_value(&self) -> Value {
            let Some(t) = self.video_tiles.as_ref() else {
                return Value::Null;
            };
            json!((0..t.tiles.len())
                .map(|i| self
                    .tile_socket(i)
                    .map_or_else(String::new, |p| p.to_string_lossy().into_owned()))
                .collect::<Vec<_>>())
        }

        /// A set of `blik-tiles-order`: the same paths as now in another order puts the tiles in it;
        /// anything else (a path missing or doubled, a tile without a socket) is "invalid parameter".
        pub(crate) fn tiles_order_set_later(&mut self, paths: &[String]) -> Result<Value, String> {
            let verbose = self.verbose;
            let Value::Array(now) = self.tiles_order_value() else {
                return Err(proto::ERR_UNAVAILABLE.to_string());
            };
            let now: Vec<&str> = now.iter().filter_map(Value::as_str).collect();
            let mut order = Vec::with_capacity(paths.len());
            for p in paths {
                match now.iter().position(|x| !x.is_empty() && x == p) {
                    Some(i) if !order.contains(&i) => order.push(i),
                    _ => {
                        if verbose {
                            eprintln!(
                                "blik: blik-tiles-order: not each tile's socket path once, in a new order"
                            );
                        }
                        return Err(proto::ERR_PARAM.to_string());
                    }
                }
            }
            if order.len() != now.len() {
                if verbose {
                    eprintln!(
                        "blik: blik-tiles-order: {} paths for {} tiles",
                        order.len(),
                        now.len()
                    );
                }
                return Err(proto::ERR_PARAM.to_string());
            }
            if let Some(t) = self.video_tiles.as_mut() {
                t.put_in_order(&order, verbose);
            }
            Ok(Value::Null)
        }

        /// The same from a socket line, the window repainted.
        pub(crate) fn tiles_order_set(
            &mut self,
            paths: &[String],
            ctx: &egui::Context,
        ) -> Result<Value, String> {
            let r = self.tiles_order_set_later(paths);
            ctx.request_repaint();
            r
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_steps_a_quarter_a_second_and_turns_again_every_four() {
        let q = |ms: u64| ring_quarters(Duration::from_millis(ms));
        assert_eq!(
            [q(0), q(999), q(1000), q(3999), q(4000), q(5000)],
            [1, 1, 2, 4, 1, 2]
        );
    }

    #[test]
    fn a_slow_button_rings_until_its_answer_or_its_wait_then_says_no_answer() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut a = Answers::default();
        assert!(a.idle());
        a.start("new", s(15), t0);
        assert!(a.ringing("new"));
        assert_eq!(a.ring("new", t0 + s(5)), Some(2));
        // the next change: its second quarter, a second in
        assert_eq!(a.tick(t0), (vec![], Some(t0 + s(1))));
        // the answer ends the ring and shows for 1.5 s
        assert!(a.done("new", "214 videos", false, t0 + s(3)));
        assert!(!a.ringing("new"));
        let p = a.plate("new", t0 + s(4)).expect("its plate shows");
        assert_eq!((p.text.as_str(), p.fail), ("214 videos", false));
        assert_eq!(a.plate("new", t0 + s(3) + PLATE_FOR), None);
        assert_eq!(a.tick(t0 + s(5)), (vec![], None));
        assert!(a.idle());
        // a wait that runs out: "no answer" in the warning look for 3 s; a late answer replaces it
        a.start("new", s(2), t0);
        assert_eq!(a.tick(t0 + s(1)), (vec![], Some(t0 + s(2))));
        let (out, next) = a.tick(t0 + s(2));
        assert_eq!(
            (out, next),
            (vec!["new".to_string()], Some(t0 + s(2) + FAIL_FOR))
        );
        let p = a.plate("new", t0 + s(3)).expect("no answer shows");
        assert_eq!((p.text.as_str(), p.fail), (NO_ANSWER, true));
        assert!(!a.done("new", "done after all", false, t0 + s(4)));
        assert_eq!(
            a.plate("new", t0 + s(4)).map(|p| p.text.as_str()),
            Some("done after all")
        );
        // an instant button's answer: no ring before; `fail` shows 3 s
        assert!(!a.done("up", "no rating", true, t0));
        assert!(a.plate("up", t0 + s(2)).is_some());
        assert_eq!(a.plate("up", t0 + FAIL_FOR), None);
        // a click restarts a ring and takes its old plate away
        a.start("up", s(5), t0 + s(1));
        assert_eq!(a.plate("up", t0 + s(1)), None);
    }

    /// Rating up, then rating down within 1.5 s: one plate, the newer; a third button's ring stays.
    #[test]
    fn a_new_plate_takes_the_older_ones_of_its_list_away() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut a = Answers::default();
        a.start("new", s(2), t0);
        a.done("up", "rating 4", false, t0);
        a.done("down", "rating 3", false, t0 + s(1));
        assert_eq!(a.plate("up", t0 + s(1)), None);
        let text = |a: &Answers, id: &str, at| a.plate(id, at).map(|p| p.text.clone());
        assert_eq!(text(&a, "down", t0 + s(1)).as_deref(), Some("rating 3"));
        assert!(a.ringing("new"));
        // "no answer" is an answer too
        a.tick(t0 + s(2));
        assert_eq!(text(&a, "new", t0 + s(2)).as_deref(), Some(NO_ANSWER));
        assert_eq!(a.plate("down", t0 + s(2)), None);
    }

    /// T-445: the two trash icons a controller can name are the carried font's.
    #[cfg(feature = "chrome-icons")]
    #[test]
    fn the_trash_icons_are_the_fonts() {
        let of = |s: &str| s.chars().next();
        assert_eq!(of(egui_phosphor::regular::TRASH), Some(TRASH_ICONS[0]));
        assert_eq!(
            of(egui_phosphor::regular::TRASH_SIMPLE),
            Some(TRASH_ICONS[1])
        );
    }
}
