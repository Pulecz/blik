//! A single video's own strip (T-495; D-415, DESIGN 44.4), under `[video] single_ui = "blik"`: the bar a
//! picture has in the same place (`picture_strip`), with a video's parts. Its core runs no osc and no
//! scripts (`video::Role::Strip`). Previous, back, pause, forward and next at the left, the band with the
//! chapters' marks, the sound with its slider and fullscreen at the right. 32 pt high in a window, 24 pt in
//! a view tile, whose fullscreen is the tile row's.
//!
//! A press or the wheel on the strip reaches no mpv, but the wheel on the band is mpv's own, as anywhere
//! on the video.

use std::time::{Duration, Instant};

use eframe::egui;

use blik_core::input::{Key, KeyChord, Mods};
use blik_core::slideshow::Order;
use blik_core::{units, Command};

use crate::glyph::{glyph_button, glyph_face, Look, SHOWN_FOR};
use crate::strip_lists::{List, Menu};
use crate::strip_parts::{
    column, draw_band, draw_fitted, draw_place_plate, draw_slider, least, px, time_at, track,
    volume_at, volume_stepped, wake_zone, wheel_steps, Wake, THUMB,
};
use crate::video_tiles::buttons::{sound_face, SoundClick};
use crate::{chrome, style, App, Host};

/// The strip's parts beside the band.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Prev,
    Back,
    Pause,
    Forward,
    Next,
    Speed,
    Audio,
    Subs,
    List,
    More,
    Sound,
    Full,
}

const LEFT: [Part; 5] = [
    Part::Prev,
    Part::Back,
    Part::Pause,
    Part::Forward,
    Part::Next,
];
const RIGHT: [Part; 7] = [
    Part::Speed,
    Part::Audio,
    Part::Subs,
    Part::List,
    Part::More,
    Part::Sound,
    Part::Full,
];
/// Who leaves a strip too narrow for its band, first to last, into more's list; pause stays.
const LEAVE: [Part; 11] = [
    Part::Back,
    Part::Forward,
    Part::Speed,
    Part::List,
    Part::Audio,
    Part::Subs,
    Part::Prev,
    Part::Next,
    Part::Full,
    Part::Sound,
    Part::More,
];

impl Part {
    fn name(self) -> &'static str {
        match self {
            Part::Prev => "prev",
            Part::Back => "back",
            Part::Pause => "pause",
            Part::Forward => "forward",
            Part::Next => "next",
            Part::Speed => "speed",
            Part::Audio => "audio",
            Part::Subs => "subs",
            Part::List => "list",
            Part::More => "more",
            Part::Sound => "sound",
            Part::Full => "full",
        }
    }

    /// Its words in more's list, where the strip has no room for it.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Part::Prev => "previous",
            Part::Back => "back",
            Part::Pause => "pause",
            Part::Forward => "forward",
            Part::Next => "next",
            Part::Speed => "speed back to 1x",
            Part::Audio => "audio ...",
            Part::Subs => "subtitles ...",
            Part::List => "files ...",
            Part::More => "more",
            Part::Sound => "mute",
            Part::Full => "fullscreen",
        }
    }

    /// The list it opens.
    fn list(self) -> Option<List> {
        match self {
            Part::Audio => Some(List::Audio),
            Part::Subs => Some(List::Subs),
            Part::List => Some(List::Files),
            Part::More => Some(List::More),
            _ => None,
        }
    }
}

/// Where the strip's parts lie.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layout {
    pub(crate) strip: egui::Rect,
    /// Left to right, the band between next and the sound.
    pub(crate) buttons: Vec<(Part, egui::Rect)>,
    pub(crate) band: egui::Rect,
    /// The slider's place over the sound icon, None in an area too low for it.
    pub(crate) column: Option<egui::Rect>,
    /// The parts it has no room for.
    pub(crate) gone: Vec<Part>,
}

/// The strip along the bottom of `r`, `side` high (`tile`: in a view tile).
pub(crate) fn layout(r: egui::Rect, side: f32, tile: bool) -> Layout {
    let strip = egui::Rect::from_min_max(egui::pos2(r.min.x, r.max.y - side), r.max);
    let mut left = LEFT.to_vec();
    let mut right: Vec<Part> = RIGHT
        .into_iter()
        .filter(|p| !tile || *p != Part::Full)
        .collect();
    let mut gone = Vec::new();
    for p in LEAVE {
        let band = r.width() - side * (left.len() + right.len()) as f32;
        let narrow = r.width() < style::TILE_NARROW && matches!(p, Part::Back | Part::Forward);
        if band >= 5.0 * side && !narrow {
            break;
        }
        if left.contains(&p) || right.contains(&p) {
            left.retain(|x| *x != p);
            right.retain(|x| *x != p);
            gone.push(p);
        }
    }
    let square =
        |x: f32| egui::Rect::from_min_size(egui::pos2(x, strip.min.y), egui::vec2(side, side));
    let from = r.min.x + side * left.len() as f32;
    let to = (r.max.x - side * right.len() as f32).max(from);
    let buttons: Vec<(Part, egui::Rect)> = left
        .iter()
        .enumerate()
        .map(|(k, p)| (*p, square(r.min.x + side * k as f32)))
        .chain(
            right
                .iter()
                .enumerate()
                .map(|(k, p)| (*p, square(to + side * k as f32))),
        )
        .collect();
    let sound = buttons.iter().find(|(p, _)| *p == Part::Sound);
    Layout {
        strip,
        column: sound.and_then(|(_, s)| column(*s, r.min.y)),
        band: egui::Rect::from_min_max(egui::pos2(from, strip.min.y), egui::pos2(to, strip.max.y)),
        buttons,
        gone,
    }
}

/// The speed as the strip says it: "1x", "1.5x", "0.25x".
fn speed_words(speed: f64) -> String {
    let s = format!("{speed:.2}");
    format!("{}x", s.trim_end_matches('0').trim_end_matches('.'))
}

/// One wheel notch: a tenth more or less, on the tenths, within mpv's own 0.1 to 10.
fn speed_stepped(speed: f64, up: bool) -> f64 {
    let tenths = (speed * 10.0).round() + if up { 1.0 } else { -1.0 };
    (tenths / 10.0).clamp(0.1, 10.0)
}

/// What the strip keeps between frames.
#[derive(Default)]
pub(crate) struct VideoStrip {
    wake: Wake,
    /// The strip and its raised slider as drawn in the last frame.
    pub(crate) rect: Option<egui::Rect>,
    pub(crate) column: Option<egui::Rect>,
    /// The video shown now has a strip, shown or hidden.
    pub(crate) has: bool,
    /// A press that began on the strip is still down: its release is not mpv's.
    pressed: bool,
    /// The pointer's place of the last seek, and of the last volume, of a press still held.
    seek_at: Option<f32>,
    volume_at: Option<f32>,
    /// The parts the last frame had no room for.
    gone: Vec<Part>,
    /// More's "loop the list" and "shuffle": what follows a video's end, for the session (T-497).
    pub(crate) loop_list: bool,
    pub(crate) order: Order,
    /// The open list (`strip_lists`).
    pub(crate) menu: Option<Menu>,
    /// A view tile's sound button: what the window says a click does, and that one came.
    pub(crate) sound: Option<SoundClick>,
    pub(crate) sound_clicked: bool,
    /// T-524: a key or the wheel changed the volume: the slider is up until then.
    turned: Option<Instant>,
    /// `--verbose`: the lines said last.
    said: Option<String>,
    said_slider: Option<String>,
    said_plate: Option<String>,
    /// The frames under the pointer of the video shown now.
    pub(crate) frames: Option<crate::video::PlaceFrames>,
}

impl VideoStrip {
    /// Whether a button event at `p` is the strip's: a press where the last frame drew it (egui gives a
    /// press to what it saw there), any press while a list is open (one outside closes it and does nothing
    /// else), and the release of such a press wherever it comes.
    pub(crate) fn takes(&mut self, p: egui::Pos2, pressed: bool) -> bool {
        if pressed {
            let on = |r: Option<egui::Rect>| r.is_some_and(|r| r.contains(p));
            self.pressed = on(self.rect) || on(self.column) || self.menu.is_some();
            return self.pressed;
        }
        std::mem::take(&mut self.pressed)
    }
}

/// A chapter of the video.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chapter {
    pub(crate) time: f64,
    pub(crate) title: String,
}

/// mpv's `chapter-list`; one without a title is called by its number.
pub(crate) fn chapters(list: Option<&serde_json::Value>) -> Vec<Chapter> {
    let Some(list) = list.and_then(serde_json::Value::as_array) else {
        return Vec::new();
    };
    let one = |(k, c): (usize, &serde_json::Value)| {
        let title = c.get("title").and_then(serde_json::Value::as_str);
        Some(Chapter {
            time: c.get("time")?.as_f64()?,
            title: title
                .filter(|t| !t.trim().is_empty())
                .map_or_else(|| format!("chapter {}", k + 1), str::to_string),
        })
    };
    list.iter().enumerate().filter_map(one).collect()
}

/// The picture's place in the plate for a video of `aspect`, inside the pictures' own.
fn frame_room(aspect: f32) -> egui::Vec2 {
    let wide = THUMB.x / aspect;
    if wide <= THUMB.y {
        egui::vec2(THUMB.x, wide)
    } else {
        egui::vec2(THUMB.y * aspect, THUMB.y)
    }
}

/// The shape of the video mpv shows, from its `track-list` (a phone's portrait clip is turned by its flag).
fn aspect_of(list: Option<&serde_json::Value>) -> Option<f32> {
    let is = |t: &&serde_json::Value| {
        t.get("type").and_then(serde_json::Value::as_str) == Some("video")
            && t.get("selected").and_then(serde_json::Value::as_bool) == Some(true)
    };
    let t = list?.as_array()?.iter().find(is)?;
    let n = |k: &str| t.get(k).and_then(serde_json::Value::as_f64);
    let par = n("demux-par").filter(|p| *p > 0.0).unwrap_or(1.0);
    let (w, h) = (n("demux-w")? * par, n("demux-h")?);
    let turned = n("demux-rotation").is_some_and(|r| r % 180.0 != 0.0);
    let (w, h) = if turned { (h, w) } else { (w, h) };
    (w > 0.0 && h > 0.0).then_some((w / h) as f32)
}

/// The hover plate's words: the time at the pointer, and the name of the chapter there.
fn plate_words(t: f64, chapters: &[Chapter]) -> String {
    match chapters.iter().rev().find(|c| c.time <= t) {
        Some(c) => format!("{}  {}", units::clock(t), units::value(&c.title)),
        None => units::clock(t),
    }
}

impl App {
    /// Whether the video this view shows has blik's strip, shown or hidden.
    pub(crate) fn has_video_strip(&self) -> bool {
        self.vid_strip.has && self.video_shown().is_some()
    }

    /// The strip's parts this frame in the video's area `rect`, or None while it is hidden or not blik's.
    pub(crate) fn video_strip_layout(
        &mut self,
        ctx: &egui::Context,
        rect: egui::Rect,
    ) -> Option<Layout> {
        if let Some(path) = self
            .video
            .as_ref()
            .and_then(crate::video::Video::refused_track)
        {
            let name = path.rsplit('/').next().unwrap_or(&path);
            self.alert(format!("no track in {name} that mpv can read"));
        }
        let window = self.host == Host::Window;
        self.vid_strip.has = self.single_ui == blik_core::config::SingleUi::Blik
            && self.video.is_some()
            && self.video_tex.is_some()
            && rect.height() >= least(self.strip_side());
        let icons = self.load_icons(ctx);
        // laid out once the icon font is live, never with word faces first (T-478)
        let ready = self.vid_strip.has && (icons || !cfg!(feature = "chrome-icons"));
        let at = layout(rect, self.strip_side(), !window);
        let core = self.video.as_ref();
        let sought = core.is_some_and(crate::video::Video::key_sought);
        let volume_key = core.and_then(crate::video::Video::volume_key);
        let s = &mut self.vid_strip;
        if sought && ready {
            s.wake.nudge(Instant::now());
        }
        if let Some(at) = volume_key.filter(|_| ready) {
            s.wake.nudge(at);
        }
        s.turned = volume_key.map(|at| at + SHOWN_FOR);
        let held = s.seek_at.is_some() || s.volume_at.is_some() || s.pressed;
        let held = s.menu.is_some() || held && ctx.input(|i| i.pointer.any_down());
        let raised = s.column;
        let on = |p: egui::Pos2| at.strip.contains(p) || raised.is_some_and(|c| c.contains(p));
        let zone = ready.then(|| wake_zone(rect, window));
        if !s.wake.step(ctx, zone, on, held) {
            (s.rect, s.column) = (None, None);
            s.said_plate = None;
            if self.verbose {
                say(&mut s.said_slider, None, "slider hidden");
                say(&mut s.said, None, "hidden");
            }
            return None;
        }
        Some(at)
    }

    /// Whether the wheel at `p` is the sound's, the speed's or the open list's.
    pub(crate) fn video_strip_wheel(&self, at: &Layout, p: egui::Pos2) -> bool {
        let turned = |b: Part| matches!(b, Part::Sound | Part::Speed);
        let sound = |(b, r): &(Part, egui::Rect)| turned(*b) && r.contains(p);
        let menu = self.vid_strip.menu.as_ref().and_then(|m| m.rect);
        let on = |r: Option<egui::Rect>| r.is_some_and(|r| r.contains(p));
        at.buttons.iter().any(sound) || on(self.vid_strip.column) || on(menu)
    }

    /// Draw the strip over the video and do what is pressed on it.
    pub(crate) fn video_strip(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        area: egui::Rect,
        at: &Layout,
    ) {
        let icons = self.load_icons(ctx);
        let verbose = self.verbose;
        let side = at.strip.height();
        let icon = style::strip_icon(side);
        let full = ctx.input(|i| i.viewport().fullscreen).unwrap_or(false);
        let salt = self.ui_id("video_strip");
        let shown = self.video_shown();
        let Some(v) = self.video.as_ref() else {
            return;
        };
        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        painter.rect_filled(at.strip, 0.0, style::TILE_STRIP_FILL);
        // under the parts: a press between them is the strip's too
        ui.interact(at.strip, salt, egui::Sense::click_and_drag());
        let s = &mut self.vid_strip;
        let hover = ctx.input(|i| i.pointer.hover_pos());
        let (playing, muted) = (v.paused() == Some(false), v.muted() == Some(true));
        let open = s.menu.as_ref().map(|m| m.from);
        let look = |part| Look {
            rest: None,
            bar: true,
            // its list is open
            lit: open == Some(part),
            off: false,
            ink: None,
        };
        let mut run = None;
        let mut over_sound = false;
        let speed = v.observed("speed").and_then(|s| s.as_f64()).unwrap_or(1.0);
        let speed_said = speed_words(speed);
        for &(part, rect) in &at.buttons {
            let (name, short, words) = match part {
                Part::Prev => ("caret-left", "<", "previous"),
                Part::Back => ("rewind", "<<", "back (Left)"),
                Part::Pause if playing => ("pause", "pause", "pause"),
                Part::Pause => ("play", "play", "play"),
                Part::Forward => ("fast-forward", ">>", "forward (Right)"),
                Part::Next => ("caret-right", ">", "next"),
                Part::Speed => (
                    "",
                    speed_said.as_str(),
                    "speed: the wheel changes it, a click is 1x",
                ),
                Part::Audio => ("music-note", "aud", "audio tracks"),
                Part::Subs => ("subtitles", "sub", "subtitles"),
                Part::List => ("list", "list", "the files"),
                Part::More => ("dots-three", "...", "more"),
                Part::Sound => {
                    let (i, w) = sound_face(s.sound.unwrap_or(SoundClick::Toggle), muted);
                    (i, "sound", w)
                }
                Part::Full if full => ("corners-in", "win", "leave fullscreen"),
                Part::Full => ("corners-out", "full", "fullscreen"),
            };
            let mut face = chrome::face(name, short, icons, icon);
            if part == Part::Speed {
                let size = if short.len() > 3 {
                    style::SMALL
                } else {
                    style::BODY
                };
                face = face.size(size * style::strip_text(side) / style::BODY);
            }
            let id = salt.with(part.name());
            // no tooltip over an open list
            let button = if open.is_some() {
                glyph_face(ui, rect, id, face, words, look(part))
            } else {
                glyph_button(ui, rect, id, face, words, look(part))
            };
            if button.clicked() {
                run = Some(part);
            }
            if part == Part::Speed && hover.is_some_and(|p| rect.contains(p)) {
                let steps = wheel_steps(ctx, "video strip");
                if !steps.is_empty() {
                    let to = steps.iter().fold(speed, |x, up| speed_stepped(x, *up));
                    v.command_soon(&["set", "speed", &format!("{to:.1}")]);
                    if verbose {
                        println!("blik: video strip speed {to:.1}");
                    }
                }
            }
            over_sound |= part == Part::Sound && hover.is_some_and(|p| rect.contains(p));
        }
        // the slider: raised by the pointer on the sound, kept while it is on the column or drags there
        let kept = s.column.is_some() && hover.zip(at.column).is_some_and(|(p, c)| c.contains(p));
        // T-524: and for 2 s by a wheel turn or a key that changed the volume
        let turned = (s.turned).map_or(Duration::ZERO, |t| {
            t.saturating_duration_since(Instant::now())
        });
        if !turned.is_zero() {
            ctx.request_repaint_after(turned);
        }
        s.column = at
            .column
            .filter(|_| over_sound || kept || s.volume_at.is_some() || !turned.is_zero());
        s.rect = Some(at.strip);
        s.gone.clone_from(&at.gone);
        // the band: a press or a drag seeks, once per pointer place
        let band = ui.interact(at.band, salt.with("band"), egui::Sense::click_and_drag());
        let duration = v.duration().filter(|d| *d > 0.0);
        if !band.is_pointer_button_down_on() {
            s.seek_at = None;
        } else if let (Some(p), Some(d)) = (band.interact_pointer_pos(), duration) {
            if s.seek_at != Some(p.x) {
                s.seek_at = Some(p.x);
                let t = time_at(p.x, at.band, d);
                v.command_soon(&["seek", &format!("{t:.3}"), "absolute"]);
                if verbose {
                    println!("blik: video strip seek {t:.2}");
                }
            }
        }
        let mut volume = v.volume();
        let mut set_volume = |want: f64| {
            v.command_soon(&["set", "volume", &format!("{want:.0}")]);
            volume = Some(want);
            if verbose {
                println!("blik: video strip volume {want:.0}");
            }
        };
        match s.column {
            Some(c) => {
                let col = ui.interact(c, salt.with("slider"), egui::Sense::click_and_drag());
                if !col.is_pointer_button_down_on() {
                    s.volume_at = None;
                } else if let Some(p) = col.interact_pointer_pos() {
                    if s.volume_at != Some(p.y) {
                        s.volume_at = Some(p.y);
                        set_volume(volume_at(p.y, track(c)));
                    }
                }
            }
            None => s.volume_at = None,
        }
        // the wheel on the sound or its slider; elsewhere it stays mpv's (`video_content`)
        let on_slider = hover.zip(s.column).is_some_and(|(p, c)| c.contains(p));
        if over_sound || on_slider {
            let steps = wheel_steps(ctx, "video strip sound");
            if let Some(now) = v.volume().filter(|_| !steps.is_empty()) {
                set_volume(steps.iter().fold(now, |x, up| volume_stepped(x, *up)));
            }
        }
        // --- what it shows ---
        let list = chapters(v.observed("chapter-list").as_ref());
        // asked for with the strip: the first answer takes a moment, and a list opens on what is on
        for name in ["track-list", "chapter", "loop-file"] {
            v.observed(name);
        }
        let marks: Vec<f64> = list.iter().map(|c| c.time).filter(|t| *t > 0.0).collect();
        let narrow = area.width() < style::TILE_NARROW;
        draw_band(&painter, at.band, v.time_pos(), duration, &marks, narrow);
        let on_band = hover.filter(|p| at.band.contains(*p) || s.seek_at.is_some());
        let place = on_band.zip(duration).map(|(p, d)| {
            let x = p.x.clamp(at.band.min.x, at.band.max.x);
            let t = time_at(x, at.band, d);
            (x, t / d * 100.0, plate_words(t, &list))
        });
        let plate = place.map(|(x, percent, words)| {
            let path = shown.as_deref();
            if s.frames.as_ref().map(crate::video::PlaceFrames::path) != path {
                s.frames = path.and_then(|p| {
                    let side = f64::from(THUMB.x.max(THUMB.y) * ctx.pixels_per_point());
                    crate::video::PlaceFrames::start(p, side, ctx, verbose)
                        .map_err(|e| eprintln!("blik: {e}"))
                        .ok()
                });
            }
            let most =
                frame_room(aspect_of(v.observed("track-list").as_ref()).unwrap_or(16.0 / 9.0));
            let galley =
                painter.layout_no_wrap(words.clone(), style::prop(style::BODY), style::OSD_TEXT);
            let line = egui::Stroke::new(1.0, style::BAND_POINTER);
            painter.vline(x, at.band.y_range(), line);
            let slot = draw_place_plate(&painter, area, at.band.min.y, x, galley, most);
            let Some((slot, frames)) = slot.zip(s.frames.as_mut()) else {
                return words;
            };
            match frames.at(percent, ctx) {
                Ok(Some(tex)) => {
                    let r = draw_fitted(&painter, slot, tex, ctx.pixels_per_point());
                    format!("{words}, frame at {}", px(r, ctx.pixels_per_point()))
                }
                Ok(None) => words,
                Err(()) => {
                    let font = style::prop(style::BODY);
                    let middle = egui::Align2::CENTER_CENTER;
                    painter.text(
                        slot.center(),
                        middle,
                        "no frame",
                        font,
                        style::PROGRESS_MUTED,
                    );
                    format!("{words}, no frame")
                }
            }
        });
        if let Some(c) = s.column {
            draw_slider(&painter, c, volume, muted);
        }
        if verbose {
            let ppp = ctx.pixels_per_point();
            let mut line = format!("blik: video strip at {}", px(at.strip, ppp));
            for (p, r) in &at.buttons {
                line += &format!("; {} at {}", p.name(), px(*r, ppp));
            }
            line += &format!("; band at {}; marks {}", px(at.band, ppp), marks.len());
            let slider = s.column.map(|c| format!("slider at {}", px(c, ppp)));
            let plate = plate.map(|words| format!("plate {words}"));
            say(&mut s.said, Some(line), "");
            say(&mut s.said_slider, slider, "slider hidden");
            say(&mut s.said_plate, plate, "");
        }
        if let Some(part) = run {
            if verbose {
                println!("blik: video strip runs {}", part.name());
            }
            self.video_strip_run(part, ctx);
        }
        self.strip_list_ui(ctx, area, at);
    }

    /// The button a list of `part` stands above: its own, or more's while the strip has no room for it.
    fn strip_list_from(&self, part: Part) -> Part {
        if self.vid_strip.gone.contains(&part) {
            Part::More
        } else {
            part
        }
    }

    /// A click on `part`: what its key does.
    pub(crate) fn video_strip_run(&mut self, part: Part, ctx: &egui::Context) {
        match part {
            Part::Prev => self.execute(Command::Prev, ctx),
            Part::Next => self.execute(Command::Next, ctx),
            Part::Full => self.execute(Command::ToggleFullscreen, ctx),
            Part::Back | Part::Forward => {
                let (key, name) = if part == Part::Back {
                    (Key::Left, "LEFT")
                } else {
                    (Key::Right, "RIGHT")
                };
                // the key's own way, with its rules at the video's two ends; mpv's where a key set of
                // the user's gives the key to blik
                if !self.video_key(&KeyChord::new(key, Mods::NONE), false, ctx) {
                    if let Some(v) = self.video.as_ref() {
                        v.key(name);
                    }
                }
            }
            Part::Audio | Part::Subs | Part::List | Part::More => {
                if let Some(list) = part.list() {
                    self.strip_list_press(list, self.strip_list_from(part));
                }
            }
            Part::Speed => {
                if let Some(v) = self.video.as_ref() {
                    v.command_soon(&["set", "speed", "1"]);
                }
            }
            Part::Pause => {
                if let Some(v) = self.video.as_ref() {
                    v.cycle_pause();
                }
            }
            // in a view tile the window knows whose sound it is (T-488)
            Part::Sound if self.vid_strip.sound.is_some() => self.vid_strip.sound_clicked = true,
            Part::Sound => {
                if let Some(v) = self.video.as_ref() {
                    v.command_soon(&["cycle", "mute"]);
                }
            }
        }
        ctx.request_repaint();
    }
}

/// `--verbose`: a line once per change; `gone` when it ended.
fn say(last: &mut Option<String>, now: Option<String>, gone: &str) {
    if *last == now {
        return;
    }
    match &now {
        Some(line) if line.starts_with("blik: ") => println!("{line}"),
        Some(line) => println!("blik: video strip {line}"),
        None if !gone.is_empty() => println!("blik: video strip {gone}"),
        None => {}
    }
    *last = now;
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn area(w: f32, h: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(100.0, 50.0), egui::vec2(w, h))
    }

    fn names(at: &Layout) -> Vec<&'static str> {
        at.buttons.iter().map(|(p, _)| p.name()).collect()
    }

    #[test]
    fn next_stands_where_a_pictures_next_does() {
        let side = style::VIEW_STRIP;
        let r = area(1280.0, 720.0);
        let at = layout(r, side, false);
        assert_eq!(
            names(&at),
            [
                "prev", "back", "pause", "forward", "next", "speed", "audio", "subs", "list",
                "more", "sound", "full"
            ]
        );
        assert_eq!(at.strip, r.with_min_y(r.max.y - side));
        assert_eq!(at.band.min.x, r.min.x + 5.0 * side);
        assert_eq!(at.band.max.x, r.max.x - 7.0 * side);
        assert!(at.gone.is_empty());
        // the same place as on a picture's strip
        let picture = crate::picture_strip::layout(r, side);
        assert_eq!(at.buttons[4].1, picture.buttons[2].1);
        // the slider stands over the sound icon
        let c = at.column.expect("720 is high enough");
        let sound = at.buttons[10].1;
        assert_eq!(
            (c.min.x, c.max.x, c.max.y),
            (sound.min.x, sound.max.x, sound.min.y)
        );
        assert_eq!(c.height(), style::SLIDER_MOST);
    }

    #[test]
    fn a_narrow_one_keeps_its_band_and_pause() {
        let side = style::VIEW_STRIP;
        assert_eq!(
            names(&layout(area(479.0, 300.0), side, false)),
            ["prev", "pause", "next", "audio", "subs", "list", "more", "sound", "full"]
        );
        assert_eq!(
            names(&layout(area(380.0, 300.0), side, false)),
            ["prev", "pause", "next", "more", "sound", "full"]
        );
        // and at the heights `[view] strip_height` allows
        for side in [style::TILE_STRIP, side, 2.0 * side] {
            for w in [60.0, 170.0, 230.0, 300.0, 400.0, 480.0, 3440.0] {
                let at = layout(area(w, 300.0), side, false);
                assert!(names(&at).contains(&"pause"), "{w}");
                assert!(
                    at.band.width() >= 5.0 * side || names(&at) == ["pause"],
                    "{w} {side}"
                );
                assert_eq!(at.gone.len() + at.buttons.len(), 12, "{w} {side}");
            }
        }
        // a view tile: fullscreen is the row's, and too low an area raises no slider
        let tile = layout(area(640.0, 60.0), style::TILE_STRIP, true);
        assert_eq!(names(&tile).last(), Some(&"sound"));
        assert_eq!(tile.column, None);
    }

    #[test]
    fn the_speed_steps_by_tenths_and_reads_short() {
        assert_eq!(
            [1.0, 1.5, 0.25, 2.0, 1.21].map(speed_words),
            ["1x", "1.5x", "0.25x", "2x", "1.21x"]
        );
        assert_eq!(speed_stepped(1.0, true), 1.1);
        assert_eq!(speed_stepped(1.21, false), 1.1);
        assert_eq!(
            (speed_stepped(0.1, false), speed_stepped(10.0, true)),
            (0.1, 10.0)
        );
    }

    #[test]
    fn a_press_on_the_strip_keeps_its_release_from_mpv() {
        let mut s = VideoStrip::default();
        let (on, off) = (egui::pos2(110.0, 60.0), egui::pos2(110.0, 400.0));
        // not drawn yet: the press is mpv's, so is its release
        assert!(!s.takes(on, true) && !s.takes(on, false));
        s.rect = Some(area(200.0, 32.0));
        assert!(s.takes(on, true));
        assert!(s.takes(off, false), "a drag's release off the strip");
        assert!(!s.takes(off, true) && !s.takes(on, false));
        // an open list: a press outside closes it and is not mpv's
        s.menu = Some(Menu::new(List::Subs, Part::Subs, None));
        assert!(s.takes(off, true) && s.takes(off, false));
    }

    #[test]
    fn the_frames_place_has_the_videos_shape() {
        let list = |w: i32, h: i32, turn: i32| {
            json!([{"type": "audio", "selected": true},
                {"type": "video", "selected": true, "demux-w": w, "demux-h": h, "demux-rotation": turn}])
        };
        let aspect = |w, h, turn| aspect_of(Some(&list(w, h, turn)));
        assert_eq!(aspect(1920, 1080, 0), Some(16.0 / 9.0));
        assert_eq!(aspect(1920, 1080, 90), Some(9.0 / 16.0));
        assert_eq!(aspect(0, 0, 0), None);
        assert_eq!(aspect_of(None), None);
        assert_eq!(frame_room(16.0 / 9.0), egui::vec2(THUMB.x, 108.0));
        assert_eq!(frame_room(9.0 / 16.0), egui::vec2(72.0, THUMB.y));
    }

    #[test]
    fn the_plate_names_the_chapter_under_the_pointer() {
        let list =
            json!([{"title": "Start", "time": 0.0}, {"title": " ", "time": 60.5}, {"time": 90.0}]);
        let c = chapters(Some(&list));
        assert_eq!(c[0].title, "Start");
        assert_eq!((c[1].time, c[1].title.as_str()), (60.5, "chapter 2"));
        assert_eq!(c[2].title, "chapter 3");
        assert_eq!(plate_words(61.0, &c), "01:01  chapter 2");
        assert_eq!(plate_words(12.0, &c[1..]), "00:12");
        assert!(chapters(None).is_empty() && chapters(Some(&json!(null))).is_empty());
    }
}
