//! What is not one value has an editor in the place of its page's rows (T-632, D-524, DESIGN 64): single colours, the folders of
//! the keys 1 to 9, the keys, the programs. Here is what the four share: the places the keys can be on, what a press on one of
//! them does, the head with the way back, a row. Each has a file of its own for the rest.

mod colours;
mod folders;
mod keys;
mod programs;

use super::paint::{says, slid, wide, Drawing, Face, Field, BACK, FIELD_H, GAP};
use super::*;
use blik_core::input::{Command, Mode};
use egui::{pos2, vec2, Id, Rect, Sense, Stroke};

use keys::Ask;

/// A place in an editor that the keys can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spot {
    // the head
    Back,
    AllFirst,
    File,
    // a colour, its field, and the sliders under the open one: colour, strength, light
    Swatch(&'static str),
    Hex(&'static str),
    Track(usize),
    // the folder of a key, and the way to look for one
    Folder(u8),
    Choose(u8),
    // where the keys count; a command's keys, one more for it, its first ones again
    Place,
    Chip(Mode, Command, KeyChord),
    Plus(Mode, Command),
    Again(Mode, Command),
    // the answers under a key
    Other,
    Away,
    There,
    Take,
    Different,
    // a program, what is under the open one, and one more
    Program(usize),
    Name,
    Starts,
    Gets,
    Up,
    Down,
    Out,
    More,
}

impl Spot {
    /// How `--verbose` calls it.
    pub(super) fn name(self) -> String {
        let of = |what: &str, m: Mode, c: Command| format!("{what}:{}:{}", m.name(), c.name());
        match self {
            Spot::Swatch(k) => format!("swatch:{k}"),
            Spot::Hex(k) => format!("hex:{k}"),
            Spot::Track(n) => format!("track:{n}"),
            Spot::Folder(n) => format!("folder:{n}"),
            Spot::Choose(n) => format!("choose:{n}"),
            Spot::Chip(m, c, k) => format!("{}:{}", of("chip", m, c), k.config_name()),
            Spot::Plus(m, c) => of("plus", m, c),
            Spot::Again(m, c) => of("again", m, c),
            Spot::Program(n) => format!("program:{n}"),
            one => format!("{one:?}").to_lowercase(),
        }
    }
}

/// What a key or the mouse asks an editor for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Do {
    /// Back to the page.
    Shut,
    Press(Spot),
    /// `Left` and `Right` on what has steps.
    Nudge(Spot, i32),
    /// A slider by the mouse.
    Put(usize, f32),
    Place(Mode),
    Gets(usize),
    /// Types there; the keys begin with all of it selected.
    Type(Spot, bool),
    /// As it was at first, or gone: `Delete` and the arrow.
    Drop(Spot),
    /// The program of this line of the list.
    Add(usize),
    /// The list goes.
    List,
}

/// The editor that is open, and what each of them keeps while the window is up.
pub(super) struct Own {
    pub(super) door: Option<Door>,
    /// The setting it belongs to.
    row: &'static str,
    /// Where the keys were last.
    last: Option<Spot>,
    /// Something changed since the rows were made.
    pub(super) stale: bool,
    tracks: Option<colours::Tracks>,
    looks: folders::Looks,
    pub(super) keys: keys::Keys,
    programs: programs::Programs,
}

impl Own {
    pub(super) fn new() -> Own {
        Own {
            door: None,
            row: "",
            last: None,
            stale: false,
            tracks: None,
            looks: folders::Looks::default(),
            keys: keys::Keys::new(),
            programs: programs::Programs::default(),
        }
    }
}

/// The title of the editor behind `door`, and what puts everything in it back.
fn title(door: Door) -> (&'static str, Option<&'static str>) {
    match door {
        Door::Colors => ("Single colours", Some("All from the theme")),
        Door::Targets => ("Folders behind the keys 1 to 9", None),
        Door::Keys => ("All keys", Some("All as at first")),
        Door::OpenWith => ("Your programs", None),
        Door::Icon => ("", None),
    }
}

/// `words` with a capital at the start.
fn capital(words: &str) -> String {
    let mut signs = words.chars();
    let first = signs.next().map(|c| c.to_uppercase());
    first.into_iter().flatten().chain(signs).collect()
}

/// Where things of these widths go, side by side with `gap` between them, in lines at most `most` wide: the line and the
/// place in it. Then how wide each line is.
fn flow(widths: &[f32], gap: f32, most: f32) -> (Vec<(usize, f32)>, Vec<f32>) {
    let mut at = Vec::with_capacity(widths.len());
    let mut lines = vec![0.0_f32];
    for w in widths {
        let mut n = lines.len() - 1;
        let mut x = if lines[n] > 0.0 { lines[n] + gap } else { 0.0 };
        if x > 0.0 && x + w > most {
            lines.push(0.0);
            (n, x) = (n + 1, 0.0);
        }
        at.push((n, x));
        lines[n] = x + w;
    }
    (at, lines)
}

impl Settings {
    /// The places of the open editor, line by line; the head is the first one.
    fn own_lines(&self) -> Vec<Vec<Spot>> {
        let Some(door) = self.own.door else {
            return Vec::new();
        };
        let mut head = vec![Spot::Back];
        head.extend(title(door).1.map(|_| Spot::AllFirst));
        head.push(Spot::File);
        let mut lines = vec![head];
        lines.extend(match door {
            Door::Colors => self.colour_lines(),
            Door::Targets => folders::lines(),
            Door::Keys => self.key_lines(),
            Door::OpenWith => self.program_lines(),
            Door::Icon => Vec::new(),
        });
        lines
    }

    /// Where the keys go in the editor when they come to it.
    pub(super) fn own_first(&self) -> Option<At> {
        let lines = self.own_lines();
        let last = self
            .own
            .last
            .filter(|l| lines.iter().flatten().any(|s| s == l));
        let first = || lines.get(1).or(lines.first())?.first().copied();
        last.or_else(first).map(At::Own)
    }

    /// `Up`, `Down`, and further with the page keys. From the buttons below up to the last line.
    pub(super) fn own_line(&self, by: i32) -> Option<Act> {
        let lines = self.own_lines();
        let to = match self.at {
            At::Own(spot) => {
                let (n, across) = lines
                    .iter()
                    .enumerate()
                    .find_map(|(n, l)| Some((n, l.iter().position(|s| *s == spot)?)))?;
                let last = lines.len() as i32 - 1;
                let to = (n as i32 + by).clamp(i32::from(by.abs() > 1), last) as usize;
                if to == n {
                    return None;
                }
                let line = lines.get(to)?;
                line.get(across.min(line.len().saturating_sub(1))).copied()
            }
            _ => lines.last()?.first().copied(),
        };
        to.map(|s| Act::Go(At::Own(s)))
    }

    /// A key on a place of an editor.
    pub(super) fn own_key(&self, spot: Spot, key: Key, repeat: bool) -> Option<Act> {
        let steps = matches!(spot, Spot::Track(_) | Spot::Place | Spot::Gets);
        let act = match key {
            Key::Enter | Key::Space => return (!repeat).then_some(Act::Own(Do::Press(spot))),
            Key::Delete => Do::Drop(spot),
            Key::Left if steps => Do::Nudge(spot, -1),
            Key::Right if steps => Do::Nudge(spot, 1),
            Key::PageDown if matches!(spot, Spot::Track(_)) => Do::Nudge(spot, -10),
            Key::PageUp if matches!(spot, Spot::Track(_)) => Do::Nudge(spot, 10),
            Key::PageDown => return self.own_line(10),
            Key::PageUp => return self.own_line(-10),
            Key::Home | Key::End => {
                let lines = self.own_lines();
                let line = if key == Key::Home {
                    lines.get(1)
                } else {
                    lines.last()
                };
                return line?.first().map(|s| Act::Go(At::Own(*s)));
            }
            Key::Left | Key::Right => {
                let lines = self.own_lines();
                let line = lines.iter().find(|l| l.contains(&spot))?;
                let at = line.iter().position(|s| *s == spot)?;
                let to = if key == Key::Right {
                    at + 1
                } else {
                    at.checked_sub(1)?
                };
                return line.get(to).map(|s| Act::Go(At::Own(*s)));
            }
            _ => return None,
        };
        Some(Act::Own(act))
    }

    /// `Esc` ends one thing at a time here too: a question, what is open, the search, the editor.
    pub(super) fn own_escape(&mut self) -> Option<Act> {
        self.follow = true;
        if let Some(ask) = self.own.keys.ask.take() {
            self.at = At::Own(ask.from());
        } else if let Some(t) = self.own.tracks.take() {
            self.at = At::Own(Spot::Swatch(t.key()));
        } else if let Some(n) = self.own.programs.shut() {
            self.at = At::Own(Spot::Program(n));
        } else if !self.search.trim().is_empty() {
            self.search.clear();
            self.keys_place();
        } else {
            return Some(Act::Own(Do::Shut));
        }
        self.said = None;
        None
    }

    /// Letters where nothing is typed: a path or a colour begins with its own first sign. True when they were taken.
    pub(super) fn own_letters(&mut self, text: &str) -> bool {
        let to = match self.at {
            At::Own(Spot::Swatch(k) | Spot::Hex(k))
                if text.starts_with(|c: char| c == '#' || c.is_ascii_digit()) =>
            {
                Spot::Hex(k)
            }
            At::Own(Spot::Folder(n)) if text.starts_with(['~', '/']) => Spot::Folder(n),
            _ => return false,
        };
        self.at = At::Own(to);
        self.typed = Some(Typed {
            at: self.at,
            text: text.to_string(),
            why: None,
        });
        true
    }

    /// The editor goes; the keys are on its setting again.
    pub(super) fn own_shut(&mut self) {
        let Some(page) = self.own.door.take().and_then(|_| page_of(self.own.row)) else {
            return;
        };
        self.own = Own {
            row: self.own.row,
            ..Own::new()
        };
        self.search.clear();
        (self.page, self.list, self.follow) = (page, None, true);
        self.at = At::Row(self.own.row);
    }

    /// After every step: the rows are made anew where something changed, and the keys are on something that is there.
    pub(super) fn own_in_sight(&mut self) {
        let Some(door) = self.own.door else {
            return;
        };
        let searching = !self.search.trim().is_empty();
        if door != Door::Keys && searching {
            // what is typed looks through all settings
            let (search, at) = (std::mem::take(&mut self.search), self.at);
            self.own_shut();
            (self.search, self.at) = (search, at);
            return;
        }
        match door {
            Door::Colors => self.tracks_follow(),
            Door::Keys => self.keys_fresh(),
            _ => {}
        }
        self.own.stale = false;
        let At::Own(spot) = self.at else {
            return;
        };
        let lines = self.own_lines();
        let there = |s: &Spot| lines.iter().flatten().any(|o| o == s);
        if !there(&spot) {
            let near = match spot {
                Spot::Chip(m, c, _) | Spot::Again(m, c) => Some(Spot::Plus(m, c)),
                Spot::Program(n) => n.checked_sub(1).map(Spot::Program),
                _ => None,
            };
            let first = lines.get(1).and_then(|l| l.first().copied());
            let to = near.filter(there).or(first).unwrap_or(Spot::Back);
            (self.at, self.list) = (At::Own(to), None);
        }
        if let At::Own(spot) = self.at {
            self.own.last = Some(spot);
        }
    }

    /// The text that a field begins with.
    pub(super) fn own_text(&self, spot: Spot) -> String {
        match spot {
            Spot::Hex(k) => colours::hex(self.colour(k)),
            Spot::Folder(n) => self.draft.folder(n).text,
            Spot::Name | Spot::Starts => self.program_text(spot),
            _ => String::new(),
        }
    }

    /// What was typed there counts. `None`: a program that is not whole yet.
    fn own_put(&mut self, spot: Spot, text: &str) -> Result<Option<Step>, String> {
        match spot {
            Spot::Hex(k) => self.colour_typed(k, text).map(Some),
            Spot::Folder(n) => {
                let step = self.draft.set_folder(n, text);
                step.map(Some).map_err(|e| format!("Key {n}: {e}"))
            }
            _ => self.program_typed(spot, text),
        }
    }

    fn own_type(&mut self, spot: Spot, all: bool) {
        self.at = At::Own(spot);
        if self.typed.as_ref().is_none_or(|t| t.at != self.at) {
            self.typed = Some(Typed {
                at: self.at,
                text: self.own_text(spot),
                why: None,
            });
        }
        if all {
            self.caret = Some((field_id(self.at), true));
        }
    }

    /// What stands at `spot`, for the eye and for a screen reader.
    pub(super) fn own_is(&self, spot: Spot) -> String {
        match spot {
            Spot::Swatch(k) | Spot::Hex(k) => colours::hex(self.colour(k)),
            Spot::Track(n) => self.track_says(n),
            Spot::Folder(n) | Spot::Choose(n) => self.draft.folder(n).text,
            Spot::Place => keys::place_name(self.own.keys.place).to_string(),
            Spot::Chip(m, c, _) | Spot::Plus(m, c) | Spot::Again(m, c) => self.keys_say(m, c),
            Spot::Program(n) => self.program_says(n),
            Spot::Name | Spot::Starts => self.program_text(spot),
            Spot::Gets => self.gets_says(),
            _ => String::new(),
        }
    }

    /// Whether what `spot` belongs to is the user's own, and whether it is changed and not saved.
    pub(super) fn own_marks(&self, spot: Spot) -> (bool, bool) {
        match spot {
            Spot::Swatch(k) | Spot::Hex(k) => {
                (self.draft.color(k).is_some(), self.draft.color_changed(k))
            }
            Spot::Folder(n) | Spot::Choose(n) => (
                self.draft.folder(n).dir.is_some(),
                self.draft.folders_changed().contains(&n),
            ),
            Spot::Chip(m, c, _) | Spot::Plus(m, c) | Spot::Again(m, c) => self.key_marks(m, c),
            Spot::Program(n) => (true, self.program_changed(n)),
            _ => (false, false),
        }
    }

    /// The line beside the buttons.
    pub(super) fn own_said(&self) -> (String, bool) {
        if let Some(ask) = &self.own.keys.ask {
            return (ask.line(), ask.is_loud());
        }
        let at = match (self.over, self.at) {
            (Some(At::Own(s)), _) | (_, At::Own(s)) => s,
            _ => return (String::new(), false),
        };
        match at {
            Spot::Swatch(k) | Spot::Hex(k) => self.colour_line(k),
            Spot::Track(_) => self.own.tracks.as_ref().map_or_else(Default::default, |t| {
                let (line, loud) = self.colour_line(t.key());
                (line, loud)
            }),
            Spot::Folder(n) | Spot::Choose(n) => (format!("[targets] {n}"), false),
            Spot::Chip(m, c, _) | Spot::Plus(m, c) | Spot::Again(m, c) => {
                (format!("[keys.{}] {}", m.name(), c.name()), false)
            }
            Spot::Program(_) | Spot::Name | Spot::Starts | Spot::Gets => {
                (format!("[open_with] {}", self.program_name(at)), false)
            }
            Spot::More => ("[open_with]".to_string(), false),
            Spot::File => ("Your editor opens it".to_string(), false),
            _ => (String::new(), false),
        }
    }
}

impl App {
    /// Opens the editor behind `door`.
    pub(super) fn settings_editor(
        &mut self,
        s: &mut Settings,
        row: &'static Row,
        door: Door,
        ctx: &egui::Context,
    ) {
        s.own = Own {
            door: Some(door),
            row: row.key,
            stale: true,
            ..Own::new()
        };
        s.page = page_of(row.key).unwrap_or(s.page);
        s.search.clear();
        (s.only, s.list) = (false, None);
        s.now = s.draft.config();
        s.own.keys.profile = self.keymap.profile().map(|p| p.name());
        if door == Door::OpenWith {
            s.own.programs.look(ctx);
        }
        // without a place yet, so that the first line has them
        s.at = At::Pages;
        s.own_in_sight();
        s.at = s.own_first().unwrap_or(At::Pages);
        s.follow = true;
    }

    /// Does what a key or a click asked an editor for.
    pub(super) fn settings_own(&mut self, s: &mut Settings, act: Do, ctx: &egui::Context) {
        s.own.keys.ask_ends(act);
        let step = match act {
            Do::Shut => {
                s.own_shut();
                return;
            }
            Do::Press(spot) => {
                (s.at, s.follow) = (At::Own(spot), true);
                self.own_press(s, spot, ctx)
            }
            Do::Nudge(spot, by) => match spot {
                Spot::Track(n) => s.track_by(n, by),
                Spot::Place => {
                    s.place_by(by);
                    None
                }
                _ => s.gets_by(by),
            },
            Do::Put(n, to) => {
                s.at = At::Own(Spot::Track(n));
                s.track_to(n, to)
            }
            Do::Place(mode) => {
                (s.at, s.own.keys.place) = (At::Own(Spot::Place), mode);
                None
            }
            Do::Gets(n) => {
                s.at = At::Own(Spot::Gets);
                s.gets_to(n)
            }
            Do::Type(spot, all) => {
                s.own_type(spot, all);
                None
            }
            Do::Drop(spot) => s.own_drop(spot),
            Do::Add(n) => s.program_add(n),
            Do::List => {
                s.list = None;
                None
            }
        };
        if let Some(step) = step {
            self.settings_step(s, step, ctx);
        }
    }

    /// `Enter` or a click on `spot`.
    fn own_press(
        &mut self,
        s: &mut Settings,
        spot: Spot,
        ctx: &egui::Context,
    ) -> Option<Result<Step, String>> {
        match spot {
            Spot::Back => s.own_shut(),
            Spot::AllFirst => {
                let step = s.draft.as_first(s.own.door?);
                if step.as_ref().is_ok_and(|step| step.rows.is_empty()) {
                    s.say("Nothing here is your own", false);
                }
                return Some(step);
            }
            Spot::File => {
                if let Some(row) = row_of(s.own.row) {
                    self.settings_file(s, row);
                }
            }
            Spot::Swatch(k) => s.tracks_open(k),
            Spot::Hex(_) | Spot::Folder(_) | Spot::Name | Spot::Starts => s.own_type(spot, true),
            Spot::Track(_) => {}
            Spot::Choose(n) => self.settings_choose(s, n, ctx),
            Spot::Place => s.place_by(1),
            Spot::Chip(..)
            | Spot::Plus(..)
            | Spot::Again(..)
            | Spot::Other
            | Spot::Away
            | Spot::There
            | Spot::Take
            | Spot::Different => return s.key_press(spot),
            Spot::Gets => return s.gets_by(1),
            Spot::Program(_) | Spot::Up | Spot::Down | Spot::Out | Spot::More => {
                return s.program_press(spot)
            }
        }
        None
    }

    /// What is typed in an editor counts now; false when it is refused, and its field says why.
    pub(super) fn settle_own(
        &mut self,
        s: &mut Settings,
        spot: Spot,
        text: &str,
        ctx: &egui::Context,
    ) -> bool {
        if text == s.own_text(spot) {
            s.typed = None;
            return true;
        }
        match s.own_put(spot, text) {
            Ok(step) => {
                s.typed = None;
                if let Some(step) = step {
                    self.settings_step(s, Ok(step), ctx);
                }
                true
            }
            Err(why) => {
                if let Some(t) = s.typed.as_mut() {
                    t.why = Some(why);
                }
                false
            }
        }
    }

    /// egui acts on some keys by itself: `Ctrl+Q` closes the window, `Ctrl` with plus, minus and 0 makes all of it larger. Not
    /// while a new key is waited for, and not where the user has given that key something to do.
    pub(crate) fn free_keys(&self, ctx: &egui::Context) {
        let waits = self
            .settings
            .as_ref()
            .is_some_and(|s| s.own.keys.ask.as_ref().is_some_and(Ask::waits));
        let ctrl = |key| {
            let mut chord = KeyChord::plain(key);
            chord.mods.ctrl = true;
            chord
        };
        let taken = |key| {
            let has = |m: &Mode| self.keymap.own(*m, &ctrl(key)).is_some();
            Mode::ALL.iter().any(has)
        };
        let quits = !waits && !taken(Key::Char('q'));
        let zooms = !waits
            && ![Key::Plus, Key::Equals, Key::Minus, Key::Char('0')]
                .map(taken)
                .contains(&true);
        ctx.options_mut(|o| {
            o.zoom_with_keyboard = zooms;
            if quits != !o.quit_shortcuts.is_empty() {
                o.quit_shortcuts = if quits {
                    egui::Options::default().quit_shortcuts
                } else {
                    Vec::new()
                };
            }
        });
    }
}

impl Settings {
    /// `Delete` or the arrow.
    fn own_drop(&mut self, spot: Spot) -> Option<Result<Step, String>> {
        match spot {
            Spot::Swatch(k) | Spot::Hex(k) => {
                self.at = At::Own(spot);
                Some(self.draft.set_color(k, None))
            }
            Spot::Folder(n) | Spot::Choose(n) => {
                self.at = At::Own(Spot::Folder(n));
                Some(self.draft.set_folder(n, ""))
            }
            Spot::Chip(..) | Spot::Plus(..) | Spot::Again(..) => self.key_drop(spot),
            Spot::Program(n) => self.program_out(n),
            _ => None,
        }
    }

    /// The open editor in the place of the page's rows.
    pub(super) fn paint_own(&mut self, ui: &mut egui::Ui, d: &mut Drawing, r: Rect, door: Door) {
        let rows = self.own_head(ui, d, r, door);
        let mut area = egui::ScrollArea::vertical()
            .id_salt("settings editor")
            .auto_shrink([false, false])
            .animated(false);
        let view = format!("{door:?} {:?} {}", self.own.keys.place, self.search);
        if self.view != view {
            area = area.vertical_scroll_offset(0.0);
            self.view = view;
        }
        let mut pane = ui.new_child(egui::UiBuilder::new().max_rect(rows));
        area.show(&mut pane, |ui| {
            ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
            match door {
                Door::Colors => self.paint_colours(ui, d),
                Door::Targets => self.paint_folders(ui, d),
                Door::Keys => self.paint_keys(ui, d),
                Door::OpenWith => self.paint_programs(ui, d),
                Door::Icon => {}
            }
            ui.add_space(16.0);
        });
    }

    /// The way back, the title, the buttons; what is left of `r` below.
    fn own_head(&mut self, ui: &mut egui::Ui, d: &mut Drawing, r: Rect, door: Door) -> Rect {
        let (words, first) = title(door);
        let line = Rect::from_min_size(
            pos2(r.left() + 12.0, r.top() + 10.0),
            vec2(r.width() - 24.0, FIELD_H),
        );
        let mut right = line.right() - GAP;
        let buttons = [(Spot::File, Some("Open the file")), (Spot::AllFirst, first)];
        for (spot, words) in buttons {
            let Some(words) = words else { continue };
            let w = wide(ui, words, style::BODY) + 24.0;
            let at = Rect::from_min_size(pos2(right - w, line.top()), vec2(w, FIELD_H));
            right -= w + 10.0;
            self.own_button(ui, d, at, spot, words, Face::Plain);
        }
        let page = PAGES[self.page].name;
        let w = wide(ui, page, style::BODY) + 34.0;
        let back = Rect::from_min_size(line.min + vec2(3.0, 0.0), vec2(w, FIELD_H));
        let id = Id::unique("settings editor back");
        let resp = ui.interact(back, id, Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(back, 4.0, d.hover);
        }
        let tip = pos2(back.left() + 10.0, back.center().y);
        let arrow = [vec2(4.0, -5.0), vec2(-1.0, 0.0), vec2(4.0, 5.0)].map(|v| tip + v);
        let ink = Stroke::new(1.6, d.dim);
        ui.painter().add(egui::Shape::line(arrow.to_vec(), ink));
        let at = back.with_min_x(back.left() + 23.0);
        d.put(ui, at, page, style::prop(style::BODY), d.dim);
        d.outline(ui, back, self.at == At::Own(Spot::Back));
        says(&resp, egui::Role::Button, format!("Back to {page}"), None);
        if resp.clicked() {
            d.acts.push(Act::Own(Do::Press(Spot::Back)));
        }
        d.place(ui, "back", back);
        // beside the way back where it has room, else below
        let title_w = wide(ui, words, style::TITLE);
        let beside = back.right() + 10.0 + title_w <= right;
        let at = if beside {
            Rect::from_x_y_ranges(back.right() + 10.0..=right, line.y_range())
        } else {
            Rect::from_x_y_ranges(
                line.left() + 21.0..=line.right(),
                line.bottom() + 2.0..=line.bottom() + 24.0,
            )
        };
        d.put(ui, at, words, style::prop(style::TITLE), d.text);
        r.with_min_y(at.bottom().max(line.bottom()) + 4.0)
    }

    fn own_button(
        &self,
        ui: &egui::Ui,
        d: &mut Drawing,
        at: Rect,
        spot: Spot,
        words: &str,
        face: Face,
    ) {
        let id = Id::unique("settings editor button").with(spot.name());
        let resp = d.button(ui, at, id, words, face, self.at == At::Own(spot));
        says(&resp, egui::Role::Button, words.to_string(), None);
        if resp.clicked() {
            d.acts.push(Act::Own(Do::Press(spot)));
        }
        d.place(ui, spot.name(), at);
    }

    /// Words side by side of which one counts; `at` is where they begin.
    #[expect(clippy::too_many_arguments, reason = "one place and its words")]
    fn own_parts(
        &self,
        ui: &egui::Ui,
        d: &mut Drawing,
        at: egui::Pos2,
        most: f32,
        spot: Spot,
        words: &[&str],
        chosen: usize,
        to: impl Fn(usize) -> Do,
    ) -> Rect {
        let widths: Vec<f32> = words
            .iter()
            .map(|w| wide(ui, w, style::BODY) + 24.0)
            .collect();
        let (places, lines) = flow(&widths, 0.0, most);
        let high = FIELD_H * lines.len() as f32;
        let wide = lines.iter().copied().fold(0.0, f32::max);
        let whole = Rect::from_min_size(at, vec2(wide, high));
        for (n, ((line, x), w)) in places.iter().zip(&widths).enumerate() {
            let part =
                Rect::from_min_size(at + vec2(*x, FIELD_H * *line as f32), vec2(*w, FIELD_H));
            let id = Id::unique("settings editor part").with(spot.name()).with(n);
            let resp = ui.interact(part, id, Sense::click());
            let on = n == chosen;
            says(
                &resp,
                egui::Role::RadioButton,
                words[n].to_string(),
                Some(on),
            );
            let fill = match (on, resp.hovered()) {
                (true, _) => d.selected,
                (_, true) => d.hover,
                _ => d.rest,
            };
            ui.painter()
                .rect(part, 0.0, fill, d.line, egui::StrokeKind::Inside);
            let font = style::prop(style::BODY);
            ui.painter().text(
                part.center(),
                egui::Align2::CENTER_CENTER,
                words[n],
                font,
                d.text,
            );
            if resp.clicked() {
                d.acts.push(Act::Own(to(n)));
            }
            d.place(ui, format!("part{n}:{}", spot.name()), part);
        }
        d.outline(ui, whole, self.at == At::Own(spot));
        d.place(ui, spot.name(), whole);
        whole
    }

    /// A field of an editor.
    #[expect(clippy::too_many_arguments, reason = "one place and its text")]
    fn own_field(
        &mut self,
        ui: &mut egui::Ui,
        d: &mut Drawing,
        at: Rect,
        spot: Spot,
        name: String,
        empty: &'static str,
        code: bool,
    ) {
        let here = At::Own(spot);
        let typed = self.typed.as_ref().filter(|t| t.at == here);
        let is = typed.is_some();
        let mut text = typed.map_or_else(|| self.own_text(spot), |t| t.text.clone());
        let was = text.clone();
        let field = Field {
            name,
            empty,
            font: if code {
                style::mono(style::SUB)
            } else {
                style::prop(style::BODY)
            },
            align: egui::Align2::LEFT_CENTER,
            bad: typed.is_some_and(|t| t.why.is_some()),
        };
        let resp = d.typed(ui, at, field_id(here), &mut text, field);
        if text != was {
            if let Some(t) = self.typed.as_mut().filter(|t| t.at == here) {
                (t.text, t.why) = (text, None);
                (self.asked, self.said) = (None, None);
            }
        }
        if !is && resp.has_focus() {
            d.acts.push(Act::Own(Do::Type(spot, false)));
        }
        d.outline(ui, at, self.at == here && !is);
        d.place(ui, spot.name(), at);
    }

    /// The arrow that takes back what is the user's own at `spot`.
    fn own_back(&self, ui: &egui::Ui, d: &mut Drawing, c: egui::Pos2, spot: Spot, words: &str) {
        let act = match spot {
            Spot::Again(..) => Do::Press(spot),
            _ => Do::Drop(spot),
        };
        let name = match spot {
            Spot::Again(..) => spot.name(),
            _ => format!("drop:{}", spot.name()),
        };
        let at = Rect::from_center_size(c, egui::Vec2::splat(BACK));
        if d.back_arrow(ui, at, &name, words) {
            d.acts.push(Act::Own(act));
        }
        d.outline(
            ui,
            at,
            self.at == At::Own(spot) && matches!(spot, Spot::Again(..)),
        );
        d.place(ui, name, at);
    }

    /// A row of an editor: its place, its ground while the keys or the pointer are on it, a dot when it is changed and not
    /// saved. `None` while it is out of sight.
    fn own_row(
        &mut self,
        ui: &mut egui::Ui,
        d: &mut Drawing,
        (spot, here, changed): (Spot, bool, bool),
        high: f32,
    ) -> Option<Rect> {
        let across = across(ui);
        let (_, r) = ui.allocate_space(vec2(across.span(), high));
        let r = Rect::from_x_y_ranges(across, r.y_range());
        if self.follow && here {
            let sight = r.with_min_y(r.top() - 40.0).with_max_y(r.bottom() + GAP);
            let none = egui::style::ScrollAnimation::none();
            ui.scroll_to_rect_animation(sight, None, none);
        }
        if !ui.is_rect_visible(r) {
            return None;
        }
        let id = Id::unique("settings editor row").with(spot.name());
        if ui.interact(r, id, Sense::click()).clicked() {
            d.acts.push(Act::Go(At::Own(spot)));
        }
        if ui.rect_contains_pointer(r) {
            d.over = Some(At::Own(spot));
        }
        if here || self.over == Some(At::Own(spot)) {
            ui.painter().rect_filled(r, 4.0, style::row_ground(d.p));
        }
        if changed {
            let c = pos2(r.left() + 7.5, r.top() + 22.0);
            ui.painter().circle_filled(c, 3.5, d.accent);
            let dot = Rect::from_center_size(c, egui::Vec2::splat(7.0));
            d.place(ui, format!("dot:{}", spot.name()), dot);
        }
        d.place(ui, format!("row:{}", spot.name()), r);
        Some(r)
    }
}

/// The room the rows of an editor have.
fn across(ui: &egui::Ui) -> egui::Rangef {
    ui.max_rect().x_range().shrink(12.0)
}

/// The name of a group of rows.
fn heading(ui: &mut egui::Ui, d: &mut Drawing, words: &str, first: bool) {
    let across = across(ui);
    ui.add_space(if first { 6.0 } else { 14.0 });
    let (at, _) = ui.allocate_exact_size(vec2(across.span(), 21.0), Sense::hover());
    let at = Rect::from_x_y_ranges(across.min + 21.0..=across.max, at.y_range());
    d.put(ui, at, words, style::prop(style::SUB), d.dim);
}

/// A sentence over the rows, on as many lines as it takes.
fn sentence(ui: &mut egui::Ui, d: &Drawing, words: &str) {
    let across = across(ui);
    ui.add_space(4.0);
    let width = across.span() - 29.0;
    let galley = ui
        .painter()
        .layout(words.to_string(), style::prop(style::SUB), d.dim, width);
    let (at, _) = ui.allocate_exact_size(vec2(across.span(), galley.size().y), Sense::hover());
    ui.painter()
        .galley(pos2(across.min + 21.0, at.top()), galley, d.dim);
    ui.add_space(4.0);
}

/// A name, and under it a sentence where there is one, in the first 44 points of `r`.
fn words(ui: &egui::Ui, d: &mut Drawing, r: Rect, name: &str, below: &str) {
    let mid = r.top() + if below.is_empty() { 22.0 } else { 14.0 };
    let at = Rect::from_x_y_ranges(r.x_range(), mid - 9.0..=mid + 9.0);
    d.put(ui, at, name, style::prop(style::BODY), d.text);
    let at = at.translate(vec2(0.0, 17.0));
    d.put(ui, at, below, style::prop(style::SUB), d.faint);
}

/// The place under a row's words for what belongs to it, with a line at its left.
fn under(ui: &egui::Ui, r: Rect, top: f32, ink: egui::Color32) -> Rect {
    let r = Rect::from_min_max(pos2(r.left() + 21.0, top), r.max - vec2(12.0, 8.0));
    let edge = Stroke::new(2.0, ink);
    ui.painter()
        .line_segment([r.left_top(), r.left_bottom()], edge);
    r.shrink2(vec2(12.0, 8.0))
}

#[cfg(test)]
mod tests {
    use super::super::paint::tests::{painted, painted_in, places};
    use super::*;
    use blik_core::config::draft::KeyTo;
    use blik_core::config::programs::Program;
    use blik_core::open_with::EditCopy;
    use std::collections::HashSet;

    /// The editor behind `door`, with something of the user's in it.
    fn open(door: Door) -> Settings {
        let mut draft = Draft::open(None).unwrap();
        let row = match door {
            Door::Colors => "colors",
            Door::Targets => "targets",
            Door::Keys => "keys",
            _ => "open_with",
        };
        draft
            .set_color("panel_background", Some([0x4a; 3]))
            .unwrap();
        draft.set_color("mark", Some([0xe0, 0x8a, 0x5a])).unwrap();
        for n in 1..=9 {
            let deep = "/a folder with a name".repeat(n * n / 3);
            draft.set_folder(n as u8, &deep).unwrap();
        }
        let k = "ctrl+alt+shift+pagedown".parse().unwrap();
        let does = |m| (m, k, KeyTo::Does(Command::Next));
        draft.set_keys(&Mode::ALL.map(does)).unwrap();
        let program = |name: &str, copy| Program {
            was: None,
            name: name.to_string(),
            argv: vec![name.to_string(), "{path}".to_string()],
            copy,
        };
        let long = "a program with a name that has no end ".repeat(5);
        let all = vec![
            program("gimp", EditCopy::Png),
            program(long.trim(), EditCopy::Same),
            program("x", EditCopy::Off),
        ];
        draft.set_programs(all).unwrap();
        let now = draft.config();
        let mut s = Settings::new(draft, now, page_of(row).unwrap());
        (s.own.door, s.own.row, s.own.stale) = (Some(door), row, true);
        s.own_in_sight();
        s
    }

    /// Every place of the open editor comes into sight when the keys are on it, inside its row and over nothing else, and none
    /// of blik's own words is cut.
    fn all_in_place(s: &mut Settings, size: egui::Vec2) {
        let mut seen = HashSet::new();
        let ctx = egui::Context::default();
        let (at, all) = (s.at, s.own_lines());
        for spot in all.into_iter().flatten() {
            let name = spot.name();
            if !seen.contains(&name) {
                (s.at, s.follow) = (At::Own(spot), true);
            }
            let hint = format!("{size} {name}");
            if seen.contains(&name) {
                continue;
            }
            let shown = painted_in(&ctx, s, size);
            assert!(
                !shown.sizing && shown.cut.is_empty(),
                "{hint}: {:?}",
                shown.cut
            );
            let at = places(&shown);
            assert!(at.contains_key(&*name), "{hint}: not in sight");
            let rows: Vec<_> = at.iter().filter(|(n, _)| n.starts_with("row:")).collect();
            if s.own_marks(spot).1 {
                let row = match spot {
                    Spot::Hex(k) => Spot::Swatch(k),
                    Spot::Choose(n) => Spot::Folder(n),
                    Spot::Chip(m, c, _) | Spot::Again(m, c) => Spot::Plus(m, c),
                    one => one,
                };
                let dot = format!("dot:{}", row.name());
                assert!(at.contains_key(&*dot), "{hint}: no dot");
            }
            let frame = ["row:", "box", "page:", "button:", "search", "line", "part"];
            // a program is opened by a click anywhere on its two lines
            let parts = at.iter().filter(|(n, _)| {
                !frame.iter().any(|f| n.starts_with(f)) && !n.starts_with("program:")
            });
            let parts: Vec<_> = parts.collect();
            for (i, (n, r)) in parts.iter().enumerate() {
                let head = ["back", "file", "allfirst", "place", "more"].contains(n);
                let inside = |(_, row): &&(&&str, &Rect)| row.expand(0.6).contains_rect(**r);
                assert!(
                    head || rows.iter().any(|row| inside(&row)),
                    "{hint}: {n} {r}"
                );
                assert!(at["box"].contains_rect(**r), "{hint}: {n} {r}");
                for (other, o) in &parts[i + 1..] {
                    let both = r.intersect(**o);
                    assert!(
                        both.width() < 1.0 || both.height() < 1.0,
                        "{hint}: {n} {r} over {other} {o}"
                    );
                }
                // the last row can be cut by the end of the list, never the one with the keys
                if **n == name {
                    assert!(r.height() >= 15.0, "{hint}: cut to {r}");
                }
                seen.insert((**n).to_string());
            }
            seen.extend(
                at.keys()
                    .filter(|n| n.starts_with("program:"))
                    .map(|n| n.to_string()),
            );
        }
        s.at = at;
    }

    const WIDTHS: [f32; 4] = [1280.0, 960.0, 959.0, 660.0];

    #[test]
    fn the_colours_have_room() {
        for size in WIDTHS.map(|w| vec2(w, 800.0)) {
            let mut s = open(Door::Colors);
            all_in_place(&mut s, size);
            for key in ["accent", "tree_cursor_idle"] {
                s.tracks_open(key);
                all_in_place(&mut s, size);
            }
        }
    }

    #[test]
    fn the_folders_have_room() {
        for size in WIDTHS.map(|w| vec2(w, 800.0)) {
            all_in_place(&mut open(Door::Targets), size);
        }
    }

    #[test]
    fn the_keys_of_every_place_have_room() {
        for size in WIDTHS.map(|w| vec2(w, 800.0)) {
            let mut s = open(Door::Keys);
            for mode in Mode::ALL {
                s.own.keys.place = mode;
                s.own_in_sight();
                all_in_place(&mut s, size);
            }
        }
    }

    /// The four things that can stand under a command, under the ones with the most keys and the longest words.
    #[test]
    fn a_question_about_a_key_has_room() {
        let mut s = open(Door::Keys);
        let taken: KeyChord = "k".parse().unwrap();
        for size in WIDTHS.map(|w| vec2(w, 800.0)) {
            for cmd in [Command::Next, Command::Fit, Command::Last] {
                let plus = Spot::Plus(Mode::Viewer, cmd);
                s.key_press(plus);
                for ask in 0..3 {
                    let shown = painted(&mut s, size);
                    let at = places(&shown);
                    assert!(shown.cut.is_empty(), "{size} {ask}: {:?}", shown.cut);
                    let row = at[&*format!("row:{}", plus.name())];
                    let answers = ["other", "away", "take", "different", "there"];
                    let answers = answers.iter().filter_map(|a| at.get(a));
                    let answers: Vec<_> = answers.collect();
                    assert_eq!(answers.len(), if ask == 0 { 0 } else { 2 }, "{size} {ask}");
                    let apart = answers.iter().all(|a| row.contains_rect(**a));
                    assert!(apart, "{size} {ask}: {answers:?} in {row}");
                    match ask {
                        0 => {
                            assert!(s.key_pressed(taken).is_none());
                        }
                        1 => {
                            s.own.keys.ask = None;
                            let mut key = s.now.keymap.chords(Mode::Viewer).into_iter();
                            let key = key.rfind(|(_, c)| *c == cmd).unwrap().0;
                            s.key_press(Spot::Chip(Mode::Viewer, cmd, key));
                        }
                        _ => s.own.keys.ask = None,
                    }
                    s.follow = true;
                }
            }
        }
    }

    #[test]
    fn the_programs_have_room() {
        for size in WIDTHS.map(|w| vec2(w, 800.0)) {
            let mut s = open(Door::OpenWith);
            all_in_place(&mut s, size);
            for n in 0..3 {
                s.program_press(Spot::Program(n));
                all_in_place(&mut s, size);
            }
            // the list of the system's: none was looked for, so there is the one by hand alone
            s.at = At::Own(Spot::More);
            (s.list, s.follow) = (Some(0), true);
            let shown = painted(&mut s, size);
            assert!(places(&shown).contains_key("line0"), "{size}");
        }
    }

    /// The head goes under the way back where the window is small, and the keys go down from it and up to it.
    #[test]
    fn the_keys_go_through_an_editor() {
        let mut s = open(Door::Keys);
        s.at = At::Own(Spot::Back);
        let go = |s: &mut Settings, key: Key| {
            let Some(Act::Go(to)) = s.key(&KeyChord::plain(key), false) else {
                panic!("{key:?} at {:?}", s.at)
            };
            s.at = to;
            s.own_in_sight();
        };
        go(&mut s, Key::Right);
        assert_eq!(s.at, At::Own(Spot::AllFirst));
        go(&mut s, Key::Down);
        assert_eq!(s.at, At::Own(Spot::Place));
        go(&mut s, Key::Down);
        let At::Own(Spot::Chip(Mode::Viewer, ..)) = s.at else {
            panic!("{:?}", s.at)
        };
        go(&mut s, Key::End);
        assert!(s.own_line(1).is_none());
        go(&mut s, Key::Home);
        assert_eq!(s.at, At::Own(Spot::Place));
        // Tab: the editor is one part, and the buttons of a page are none
        let mut there = Vec::new();
        for _ in 0..5 {
            go(&mut s, Key::Tab);
            there.push(s.at);
        }
        let ends = [Button::Cancel, Button::Save].map(At::Button);
        assert_eq!(there[..2], ends);
        assert_eq!(there[2..], [At::Search, At::Pages, At::Own(Spot::Place)]);
        // a letter in the others looks through all settings
        let mut s = open(Door::Colors);
        s.at = At::Own(Spot::Swatch("accent"));
        s.letters("z");
        s.own_in_sight();
        assert_eq!((s.own.door, &*s.search, s.at), (None, "z", At::Search));
        let mut s = open(Door::Colors);
        s.at = At::Own(Spot::Swatch("accent"));
        s.letters("#");
        assert_eq!(s.at, At::Own(Spot::Hex("accent")));
        assert!(s.typing() && s.search.is_empty());
        // Esc: the text, the sliders, the editor
        assert_eq!(s.escape(), None);
        s.tracks_open("accent");
        assert_eq!((s.escape(), s.at), (None, At::Own(Spot::Swatch("accent"))));
        assert_eq!(s.escape(), Some(Act::Own(Do::Shut)));
        s.own_shut();
        assert_eq!((s.own.door, s.at), (None, At::Row("colors")));
    }

    #[test]
    fn what_has_no_room_beside_the_others_begins_a_line() {
        assert_eq!(flow(&[], 8.0, 100.0), (vec![], vec![0.0]));
        let (at, lines) = flow(&[40.0, 40.0, 40.0, 200.0, 10.0], 8.0, 100.0);
        assert_eq!(at, [(0, 0.0), (0, 48.0), (1, 0.0), (2, 0.0), (3, 0.0)]);
        assert_eq!(lines, [88.0, 40.0, 200.0, 10.0]);
    }

    #[test]
    fn a_name_begins_with_a_capital() {
        assert_eq!(capital("next picture"), "Next picture");
        assert_eq!(capital(""), "");
    }
}
