//! The settings window (T-627, D-518, DESIGN 63): every setting of config.toml in plain words, over what it changes. What
//! stands in it is blik-core's table (`config/pages.rs`), what is changed and not saved its `Draft`. Here is what a key, a
//! click and a typed text do; `settings/paint.rs` draws it.

mod editor;
mod paint;
mod words;

use std::collections::HashSet;

use blik_core::config::draft::{Draft, Step};
use blik_core::config::pages::{self, number, Control, Door, Row, Value, PAGES};
use blik_core::config::LoadedConfig;
use blik_core::{Key, KeyChord, Mods};
use eframe::egui;

use editor::{Do, Own, Spot};

use crate::app::frame::{event_chords, to_core_key, to_core_mods};
use crate::app::video_view::Host;
use crate::{style, App};

/// Whether this build plays videos: the settings for them are left out else.
const VIDEOS: bool = cfg!(feature = "video");

/// Where the keys are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    Search,
    Only,
    Pages,
    Row(&'static str),
    /// In the editor that is open in the place of the rows.
    Own(Spot),
    Button(Button),
}

/// The buttons under the pages, from the left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    PageDefaults,
    AllDefaults,
    Cancel,
    Save,
}

/// What a key or the mouse asks for.
#[derive(Clone, Debug, PartialEq)]
enum Act {
    Set(&'static Row, Option<Value>),
    /// Types into the setting's field; the keys begin with all of it selected.
    Type(&'static Row, bool),
    /// Opens the setting's list, or closes it.
    List(&'static Row),
    Door(&'static Row, Door),
    Own(Do),
    Page(usize),
    /// The keys go there, by a key: what is typed has to count first.
    Go(At),
    Only,
    Defaults(Button),
    /// `Esc` on the window itself.
    Leave,
    Cancel,
    Save,
}

/// Who asked once to go while changes are not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Asked {
    Esc,
    Quit,
}

/// A text that is being typed, or was refused.
struct Typed {
    at: At,
    text: String,
    why: Option<String>,
}

/// What the line beside the buttons says.
struct Said {
    words: String,
    loud: bool,
}

pub(crate) struct Settings {
    draft: Draft,
    /// What ran when the window opened: `Cancel` gives it back.
    before: LoadedConfig,
    /// What an editor shows: the settings as a start would have them now.
    now: LoadedConfig,
    /// The editor in the place of the rows.
    own: Own,
    /// The list of folders is up: the settings wait behind it.
    away: bool,
    /// The settings that were other than that for a moment.
    touched: Vec<&'static Row>,
    page: usize,
    at: At,
    /// The row of this page the keys were on last.
    row: Option<&'static str>,
    search: String,
    /// Only what is not blik's default.
    only: bool,
    /// The open list of the row with the keys: the line they are on.
    list: Option<usize>,
    /// The three cats are up.
    cats: bool,
    typed: Option<Typed>,
    asked: Option<Asked>,
    said: Option<Said>,
    /// The row under the pointer, while the pointer moved last.
    over: Option<At>,
    /// The pointer is on a button for defaults.
    kept: bool,
    /// A key moved: its row comes into sight.
    follow: bool,
    /// What the rows were drawn for last: another page begins at its top.
    view: String,
    /// egui's own focus is in one of our fields since the last frame, so it takes the typed letters.
    fielded: bool,
    /// Where the caret goes next: a field, and whether all of it is selected.
    caret: Option<(egui::Id, bool)>,
    /// The user's own themes.
    themes: Vec<String>,
    /// The frame that opened it, and how many of its events came before: they are not for it.
    earlier: (u64, usize),
    /// `--verbose`: what was said last, and where things are.
    told: String,
    placed: String,
}

fn row_of(key: &str) -> Option<&'static Row> {
    pages::all().find(|p| p.row.key == key).map(|p| p.row)
}

fn page_of(key: &str) -> Option<usize> {
    let page = pages::all().find(|p| p.row.key == key)?.page;
    PAGES.iter().position(|p| p.id == page.id)
}

/// `3 changes`, `1 change`.
fn changes(n: usize) -> String {
    format!("{n} {}", if n == 1 { "change" } else { "changes" })
}

fn is_door(row: &Row) -> bool {
    matches!(row.control, Control::Door(_))
}

impl Settings {
    fn new(draft: Draft, before: LoadedConfig, page: usize) -> Settings {
        let themes = draft.themes();
        Settings {
            themes: themes.map_or(Vec::new(), |d| blik_core::config::own_themes(&d)),
            draft,
            now: before.clone(),
            before,
            own: Own::new(),
            away: false,
            touched: Vec::new(),
            page,
            at: At::Pages,
            row: None,
            search: String::new(),
            only: false,
            list: None,
            cats: false,
            typed: None,
            asked: None,
            said: None,
            over: None,
            kept: false,
            follow: false,
            view: String::new(),
            fielded: false,
            caret: None,
            earlier: (0, 0),
            told: String::new(),
            placed: String::new(),
        }
    }

    /// Whether what is shown comes from all pages.
    fn over_all(&self) -> bool {
        self.only || !self.search.trim().is_empty()
    }

    /// The groups in sight, each with its heading: those of the page, or what was found on all of them.
    fn shown(&self) -> Vec<(String, Vec<&'static Row>)> {
        let all = self.over_all();
        let mut out: Vec<(String, Vec<&'static Row>)> = Vec::new();
        for p in pages::find(&self.search) {
            let here = all || p.page.id == PAGES[self.page].id;
            let own = !self.only || self.draft.is_own(p.row);
            if !here || !own || !p.row.is_here(VIDEOS) {
                continue;
            }
            let head = match all {
                true => format!("{}: {}", p.page.name, p.group.name),
                false => p.group.name.to_string(),
            };
            match out.last_mut() {
                Some((h, rows)) if *h == head => rows.push(p.row),
                _ => out.push((head, vec![p.row])),
            }
        }
        out
    }

    /// The rows in sight, from the top.
    fn order(&self) -> Vec<&'static Row> {
        self.shown()
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .collect()
    }

    /// The words to pick from for `row`: the file's and what a person reads. The user's own themes are among them.
    fn choices(&self, row: &Row) -> Vec<(String, String)> {
        let table = row.control.choices().iter();
        let mut all: Vec<_> = table
            .map(|(w, said)| (w.to_string(), said.to_string()))
            .collect();
        if matches!(row.control, Control::Theme(_)) {
            all.extend(self.themes.iter().map(|t| (t.clone(), t.clone())));
        }
        all
    }

    /// Which of them it is now.
    fn chosen(&self, row: &Row) -> Option<usize> {
        let now = row.control.text(self.draft.value(row).as_ref());
        self.choices(row).iter().position(|(word, _)| *word == now)
    }

    fn pick(&self, row: &'static Row, n: usize) -> Option<Act> {
        let (word, _) = self.choices(row).into_iter().nth(n)?;
        Some(Act::Set(row, row.control.picked(&word)))
    }

    /// What `row` says now, for the eye and for a screen reader.
    fn words(&self, row: &Row) -> String {
        match row.control {
            Control::Door(door) => behind(door, self.draft.count(door)),
            c => c.words(self.draft.value(row).as_ref()),
        }
    }

    /// Its name and its marks, as a screen reader says them.
    fn name(&self, row: &Row) -> String {
        format!("{}{}", row.name, self.marks(row))
    }

    fn marks(&self, row: &Row) -> String {
        let mut out = String::new();
        for (there, mark) in [
            (self.draft.is_changed(row), ", changed"),
            (self.draft.is_own(row), ", not the default"),
            (row.next_start, ", next start"),
        ] {
            if there {
                out.push_str(mark);
            }
        }
        out
    }

    /// Whether the keys go into a text.
    fn typing(&self) -> bool {
        match self.at {
            At::Search => true,
            at => self.typed.as_ref().is_some_and(|t| t.at == at),
        }
    }

    fn field(&self) -> Option<egui::Id> {
        match self.at {
            At::Search => Some(search_id()),
            at if self.typing() => Some(field_id(at)),
            _ => None,
        }
    }

    /// The row the keys go to from the pages.
    fn first_row(&self) -> Option<At> {
        if self.own.door.is_some() {
            return self.own_first();
        }
        let rows = self.order();
        let last = self.row.filter(|k| rows.iter().any(|r| r.key == *k));
        last.or(rows.first().map(|r| r.key)).map(At::Row)
    }

    /// `Tab`: the parts in their order.
    fn part(&self, on: bool) -> At {
        let door = self.own.door.is_some();
        let mut parts = vec![At::Search, At::Only, At::Pages];
        parts.extend(self.first_row());
        parts.extend(
            [
                Button::PageDefaults,
                Button::AllDefaults,
                Button::Cancel,
                Button::Save,
            ]
            .map(At::Button),
        );
        // an editor has its own way back to what was at first
        let page = |p: &At| {
            matches!(
                p,
                At::Only | At::Button(Button::PageDefaults | Button::AllDefaults)
            )
        };
        parts.retain(|p| !door || !page(p));
        let here = |p: &At| match (p, self.at) {
            (At::Row(_), At::Row(_)) | (At::Own(_), At::Own(_)) => true,
            (p, at) => *p == at,
        };
        let n = parts.len();
        let at = parts.iter().position(here).unwrap_or(0);
        parts[(at + if on { 1 } else { n - 1 }) % n]
    }

    /// `Up` and `Down`.
    fn line(&self, down: bool) -> Option<Act> {
        let rows = self.order();
        Some(match self.at {
            At::Pages => {
                let here = pages_here();
                let at = here.iter().position(|p| *p == self.page)?;
                let to = if down { at + 1 } else { at.checked_sub(1)? };
                Act::Page(*here.get(to)?)
            }
            At::Row(key) => {
                let at = rows.iter().position(|r| r.key == key)?;
                let to = if down { at + 1 } else { at.checked_sub(1)? };
                Act::Go(At::Row(rows.get(to)?.key))
            }
            At::Search | At::Only if down => Act::Go(self.first_row()?),
            At::Own(_) => return self.own_line(if down { 1 } else { -1 }),
            At::Button(_) if !down && self.own.door.is_some() => return self.own_line(-1),
            At::Button(_) if !down => Act::Go(At::Row(rows.last()?.key)),
            _ => return None,
        })
    }

    /// `Enter` and `Space`: what a click on the control does.
    fn press(&self, row: &'static Row) -> Option<Act> {
        let value = self.draft.value(row);
        match row.control {
            Control::Switch(on, off) => {
                let word = if row.control.is_on(value.as_ref()) {
                    off
                } else {
                    on
                };
                Some(Act::Set(row, row.control.picked(word)))
            }
            Control::Beside(words) => {
                let next = self.chosen(row).map_or(0, |n| (n + 1) % words.len());
                self.pick(row, next)
            }
            Control::One(_) | Control::Theme(_) => Some(Act::List(row)),
            Control::Door(door) => Some(Act::Door(row, door)),
            _ => Some(Act::Type(row, true)),
        }
    }

    /// `Left` and `Right`: one step.
    fn nudge(&self, row: &'static Row, up: bool) -> Option<Act> {
        let value = self.draft.value(row);
        match row.control {
            Control::Switch(on, off) => {
                let turned = row.control.is_on(value.as_ref()) != up;
                turned.then(|| Act::Set(row, row.control.picked(if up { on } else { off })))
            }
            Control::Beside(_) | Control::One(_) | Control::Theme(_) => {
                let to = match self.chosen(row) {
                    Some(n) if up => n + 1,
                    Some(n) => n.checked_sub(1)?,
                    None => 0,
                };
                self.pick(row, to)
            }
            Control::Number(s) => {
                let now = value.as_ref().and_then(number).unwrap_or(s.low);
                let next = s.next(now, up);
                (next != now).then(|| Act::Set(row, Some(s.value(next))))
            }
            _ => None,
        }
    }

    /// A key while a list is open.
    fn list_key(&mut self, row: &'static Row, n: usize, chord: &KeyChord) -> Option<Act> {
        let all = self.choices(row);
        let last = all.len().saturating_sub(1);
        self.list = Some(match chord.key {
            Key::Down => (n + 1).min(last),
            Key::Up => n.saturating_sub(1),
            Key::Home | Key::PageUp => 0,
            Key::End | Key::PageDown => last,
            Key::Enter | Key::Space => return self.pick(row, n),
            Key::Esc | Key::Tab => {
                self.list = None;
                return None;
            }
            // the next one that begins with it
            Key::Char(c) if chord.mods == Mods::NONE => {
                let begins = |i: &usize| all[*i].1.to_lowercase().starts_with(c);
                (n + 1..=last).chain(0..=n).find(begins).unwrap_or(n)
            }
            _ => n,
        });
        self.follow = true;
        None
    }

    /// What a key does. The letters of a text do not come here.
    fn key(&mut self, chord: &KeyChord, repeat: bool) -> Option<Act> {
        self.over = None;
        let (key, mods) = (chord.key, chord.mods);
        let ctrl = Mods {
            ctrl: true,
            ..Mods::NONE
        };
        match key {
            Key::Char('s') if mods == ctrl => return (!repeat).then_some(Act::Save),
            Key::Char(',') if mods == ctrl => return (!repeat).then_some(Act::Leave),
            _ => {}
        }
        let row = match self.at {
            At::Row(key) => row_of(key),
            _ => None,
        };
        if let (Some(n), Some(row)) = (self.list, row) {
            return self.list_key(row, n, chord);
        }
        if let (Some(n), At::Own(_)) = (self.list, self.at) {
            return self.add_key(n, chord);
        }
        if key == Key::Esc {
            return (!repeat).then(|| self.escape()).flatten();
        }
        if key == Key::Tab && !mods.ctrl && !mods.alt {
            return Some(Act::Go(self.part(!mods.shift)));
        }
        if mods != Mods::NONE {
            return None;
        }
        let typing = self.typing();
        match (key, self.at) {
            (Key::Up | Key::Down, _) => self.line(key == Key::Down),
            (Key::Enter, At::Search) => self.first_row().map(Act::Go),
            (Key::Enter, at) if typing => self.next_field().or(Some(Act::Go(at))),
            // the field had not got egui's focus yet
            (Key::Backspace, _) if typing && !self.fielded => {
                match self.typed.as_mut() {
                    Some(t) => t.text.pop(),
                    None => self.search.pop(),
                };
                None
            }
            _ if typing => None,
            (_, At::Own(spot)) => self.own_key(spot, key, repeat),
            (Key::Home, At::Row(_)) => self.order().first().map(|r| Act::Go(At::Row(r.key))),
            (Key::End, At::Row(_)) => self.order().last().map(|r| Act::Go(At::Row(r.key))),
            (Key::Right | Key::Enter | Key::Space, At::Pages) => self.first_row().map(Act::Go),
            (Key::Enter | Key::Space, At::Only) => (!repeat).then_some(Act::Only),
            (Key::Enter | Key::Space, At::Button(b)) => (!repeat).then_some(match b {
                Button::Cancel => Act::Cancel,
                Button::Save => Act::Save,
                b => Act::Defaults(b),
            }),
            (Key::Left | Key::Right, At::Button(_)) => {
                let to = self.part(key == Key::Right);
                matches!(to, At::Button(_)).then_some(Act::Go(to))
            }
            (Key::Enter | Key::Space, At::Row(_)) => {
                row.filter(|_| !repeat).and_then(|r| self.press(r))
            }
            (Key::Left | Key::Right, At::Row(_)) => {
                row.and_then(|r| self.nudge(r, key == Key::Right))
            }
            (Key::Delete, At::Row(_)) => row.filter(|r| !is_door(r)).map(|r| Act::Set(r, None)),
            _ => None,
        }
    }

    /// `Esc` ends one thing at a time: the typed text, the search, what is shown of all pages, the window.
    fn escape(&mut self) -> Option<Act> {
        if self.typed.take().is_some() {
            self.said = None;
        } else if self.own.door.is_some() {
            return self.own_escape();
        } else if self.over_all() {
            self.search.clear();
            self.only = false;
            // the row that had the keys, on its own page
            match self.row.and_then(|k| Some((k, page_of(k)?))) {
                Some((key, page)) if self.at != At::Pages => {
                    (self.page, self.at, self.follow) = (page, At::Row(key), true);
                }
                _ => self.at = At::Pages,
            }
        } else {
            return Some(Act::Leave);
        }
        None
    }

    /// Letters while no field has egui's focus: they begin the search, a digit on a number's row its text.
    fn letters(&mut self, text: &str) {
        if self.list.is_some() || text.chars().any(char::is_control) {
            return;
        }
        if self.typing() {
            match self.typed.as_mut().filter(|_| self.at != At::Search) {
                Some(t) => t.text.push_str(text),
                None => self.search.push_str(text),
            }
        } else if !text.trim().is_empty() && !self.own_letters(text) {
            let digit = text.starts_with(|c: char| c.is_ascii_digit());
            let number = |key| row_of(key).is_some_and(|r| matches!(r.control, Control::Number(_)));
            if digit && matches!(self.at, At::Row(key) if number(key)) {
                self.typed = Some(Typed {
                    at: self.at,
                    text: text.to_string(),
                    why: None,
                });
            } else {
                self.at = At::Search;
                self.search.push_str(text);
            }
        }
        self.caret = self.field().map(|id| (id, false));
        (self.asked, self.said) = (None, None);
    }

    /// The line beside the buttons, and whether it is a refusal or a warning.
    fn line_said(&self) -> (String, bool) {
        // the next key is taken for something: nothing else is said meanwhile, but why it did not do
        if self.waits() && self.said.is_none() {
            return self.own_said();
        }
        if let Some(why) = self.typed.as_ref().and_then(|t| t.why.as_ref()) {
            return (why.clone(), true);
        }
        let n = self.draft.unsaved();
        if let Some(said) = &self.said {
            return (said.words.clone(), said.loud);
        }
        if let Some(again) = self.asked.filter(|_| n > 0) {
            let (is, them) = if n == 1 {
                ("is", "it")
            } else {
                ("are", "them")
            };
            let again = match again {
                Asked::Esc => format!("Press Esc again to discard {them}"),
                Asked::Quit => format!("Close blik again to discard {them}"),
            };
            return (format!("{} {is} not saved. {again}.", changes(n)), true);
        }
        if self.kept
            || matches!(
                self.at,
                At::Button(Button::PageDefaults | Button::AllDefaults)
            )
        {
            return (
                "Custom shortcuts, folders, colours and programs are kept.".to_string(),
                false,
            );
        }
        if self.own.door.is_some() {
            return self.own_said();
        }
        let row = match self.over.unwrap_or(self.at) {
            At::Row(key) => row_of(key),
            _ => None,
        };
        (row.map_or(String::new(), place), false)
    }

    fn say(&mut self, words: impl Into<String>, loud: bool) {
        self.said = Some(Said {
            words: words.into(),
            loud,
        });
    }

    /// After every step: the keys are on something that is in sight.
    fn in_sight(&mut self) {
        self.own_in_sight();
        if let At::Row(key) = self.at {
            if self.order().iter().any(|r| r.key == key) {
                self.row = Some(key);
            } else {
                self.at = self.first_row().unwrap_or(At::Pages);
                self.list = None;
            }
        }
    }

    /// egui's own focus follows the keys: into a field while something is typed, else nowhere.
    fn hand_focus(&mut self, ctx: &egui::Context) {
        let want = self.field().filter(|_| self.list.is_none() && !self.cats);
        let has = ctx.memory(|m| m.focused());
        if want != has {
            ctx.memory_mut(|m| match (want, has) {
                (Some(id), _) => m.request_focus(id),
                (None, Some(id)) => m.surrender_focus(id),
                (None, None) => {}
            });
        }
        self.fielded = want.is_some();
        if let Some((id, all)) = self.caret.take().filter(|(id, _)| want == Some(*id)) {
            use egui::text::{CCursor, CCursorRange};
            let text = self.typed.as_ref().filter(|_| self.at != At::Search);
            let end = text.map_or(&self.search, |t| &t.text).chars().count();
            let from = if all { 0 } else { end };
            let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
            let range = CCursorRange::two(CCursor::new(from), CCursor::new(end));
            state.cursor.set_char_range(Some(range));
            state.store(ctx, id);
        }
    }

    /// `--verbose`: where the keys are and what the row says, when that changes.
    fn tell(&mut self) {
        let at = match self.at {
            At::Row(key) => key.to_string(),
            At::Button(b) => format!("{b:?}"),
            At::Own(spot) => spot.name(),
            at => format!("{at:?}"),
        };
        let (is, marks) = match self.at {
            At::Row(key) => {
                row_of(key).map_or_else(Default::default, |r| (self.words(r), self.marks(r)))
            }
            At::Own(spot) => {
                let (own, changed) = self.own_marks(spot);
                let changed = if changed { ", changed" } else { "" };
                let own = if own { ", custom" } else { "" };
                (self.own_is(spot), format!("{changed}{own}"))
            }
            _ => Default::default(),
        };
        let (line, loud) = self.line_said();
        let list = self.list.map_or("-".to_string(), |n| n.to_string());
        let typed = self
            .typed
            .as_ref()
            .map_or("-".to_string(), |t| format!("{:?}", t.text));
        let told = format!(
            "page={} at={at} is={is:?} marks={marks:?} unsaved={} list={list} typed={typed} search={:?} only={} loud={loud} line={line:?}",
            PAGES[self.page].id,
            self.draft.unsaved(),
            self.search,
            self.only,
        );
        if told != self.told {
            println!("blik: settings {told}");
            self.told = told;
        }
    }
}

/// Where a setting stands, for the line beside the buttons: its name in the file.
fn place(row: &'static Row) -> String {
    match row.control {
        Control::Door(Door::Icon) => "The menu View, Icon".to_string(),
        _ => row.in_file(),
    }
}

/// What is behind a door, in a few words.
fn behind(door: Door, count: Option<usize>) -> String {
    let n = count.unwrap_or(0);
    let count = |none: &str, one: &str, many: &str| match n {
        0 => none.to_string(),
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    };
    let custom = || count(words::DEFAULT, words::CUSTOM, words::CUSTOM);
    match door {
        Door::Icon => blik_core::names::capital(blik_core::icon::picked().says()),
        Door::Colors | Door::Keys => custom(),
        Door::Targets => count(words::NONE, "folder", "folders"),
        Door::OpenWith => count(words::NONE, "program", "programs"),
    }
}

/// The pages that hold a setting this build has.
fn pages_here() -> Vec<usize> {
    let here: HashSet<&str> = pages::all()
        .filter(|p| p.row.is_here(VIDEOS))
        .map(|p| p.page.id)
        .collect();
    let all = PAGES.iter().enumerate();
    all.filter(|(_, p)| here.contains(p.id))
        .map(|(n, _)| n)
        .collect()
}

fn search_id() -> egui::Id {
    egui::Id::unique("settings search")
}

fn field_id(at: At) -> egui::Id {
    let id = egui::Id::unique("settings field");
    match at {
        At::Own(spot) => id.with(spot.name()),
        At::Row(key) => id.with(key),
        _ => id,
    }
}

impl App {
    /// `Ctrl+,`: the settings over the window.
    pub(crate) fn open_settings(&mut self, ctx: &egui::Context) {
        if self.settings.is_some() {
            return;
        }
        if self.host != Host::Window {
            self.alert("settings: the whole window has them, not one tile");
            return;
        }
        let mut draft = match Draft::open(self.config_file.as_deref()) {
            Ok(draft) => draft,
            Err(e) => {
                self.alert(format!("settings: config.toml has an error: {e}"));
                return;
            }
        };
        draft.folders_are(&self.targets);
        let before = self.as_running(draft.config());
        if self.verbose {
            println!("blik: settings open on {}", PAGES[self.settings_page].id);
        }
        let mut s = Settings::new(draft, before, self.settings_page);
        s.earlier = (ctx.cumulative_frame_nr(), self.events_before(ctx));
        self.settings = Some(s);
        ctx.request_repaint();
    }

    /// How many of this frame's events came before the settings: all of them after a click, else up to the key that opened them.
    /// What was typed behind it, in the same moment, is for them.
    fn events_before(&self, ctx: &egui::Context) -> usize {
        ctx.input(|i| {
            let events = &i.raw.events;
            let by = self.key_now.and_then(|by| {
                events.iter().position(|e| {
                    matches!(e, egui::Event::Key { key, pressed: true, .. } if to_core_key(*key) == Some(by.key))
                })
            });
            by.map_or(events.len(), |n| n + 1)
        })
    }

    /// The window while it is up: drawn, then what the mouse and the keys of this frame ask for. The keys come second, for
    /// a field takes its letters while it is drawn, and an `Enter` behind them has to find them there.
    pub(crate) fn show_settings(&mut self, ctx: &egui::Context) {
        let Some(mut s) = self.settings.take() else {
            return;
        };
        if self.dialog.is_some() {
            self.settings = Some(s);
            return;
        }
        if std::mem::take(&mut s.away) {
            // the key that ended the list of folders is not for the settings
            let events = ctx.input(|i| i.raw.events.len());
            s.earlier = (ctx.cumulative_frame_nr(), events);
        }
        s.look_again(ctx);
        let painted = s.paint(ctx, &self.palette);
        let mut stays = true;
        let mut did = !painted.acts.is_empty();
        for act in painted.acts {
            stays = stays && self.settings_do(&mut s, act, ctx);
            s.own_in_sight();
        }
        if stays && s.cats {
            did |= self.settings_cats(&mut s, ctx);
        } else if stays && !self.exit_dialog {
            let events = ctx.input(|i| i.raw.events.clone());
            let (frame, before) = s.earlier;
            let before = if frame == ctx.cumulative_frame_nr() {
                before
            } else {
                0
            };
            let chords = event_chords(ctx);
            // what a key types comes right behind it: not where the key itself was the answer
            let mut taken = false;
            for (event, chord) in events.iter().zip(chords).skip(before) {
                did = true;
                let types = matches!(event, egui::Event::Text(_));
                if s.waits() {
                    taken = true;
                    self.settings_key(&mut s, event, chord, ctx);
                } else if !(taken && types) {
                    taken = false;
                    stays = self.settings_event(&mut s, event, ctx);
                }
                s.own_in_sight();
                if !stays {
                    break;
                }
            }
        }
        if did {
            ctx.request_repaint();
        }
        if !stays {
            self.settings_page = s.page;
            ctx.memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            return;
        }
        s.in_sight();
        s.hand_focus(ctx);
        if self.verbose && !painted.sizing {
            s.tell();
            if s.placed != painted.places {
                println!("blik: settings places {}", painted.places);
                if !painted.cut.is_empty() {
                    println!("blik: settings cut {:?}", painted.cut);
                }
                s.placed = painted.places;
            }
        }
        self.settings = Some(s);
    }

    /// An event while the next key is the new one for a command.
    fn settings_key(
        &mut self,
        s: &mut Settings,
        event: &egui::Event,
        chord: Option<(KeyChord, bool)>,
        ctx: &egui::Context,
    ) {
        match (event, chord) {
            (_, Some((chord, false))) => {
                if let Some(step) = s.key_pressed(chord) {
                    self.settings_step(s, step, ctx);
                }
            }
            // egui makes the clipboard's text of it, and while that is empty only the key's way up is there
            (egui::Event::Paste(_), _) => s.no_key("ctrl+v"),
            (
                egui::Event::Key {
                    key: egui::Key::V,
                    pressed: false,
                    modifiers,
                    ..
                },
                _,
            ) if modifiers.command => s.no_key("ctrl+v"),
            (
                egui::Event::Key {
                    key, pressed: true, ..
                },
                None,
            ) if to_core_key(*key).is_none() && !only_modifies(*key) => {
                s.no_key(&format!("{key:?}").to_lowercase())
            }
            _ => {}
        }
    }

    /// One key or letter. False when the window closes.
    fn settings_event(
        &mut self,
        s: &mut Settings,
        event: &egui::Event,
        ctx: &egui::Context,
    ) -> bool {
        match event {
            egui::Event::Key {
                key,
                pressed: true,
                repeat,
                modifiers,
                ..
            } => {
                let Some(key) = to_core_key(*key) else {
                    return true;
                };
                let typing = s.typing();
                let chord = KeyChord::new(key, to_core_mods(*modifiers));
                let stays = match s.key(&chord, *repeat) {
                    Some(act) => self.settings_do(s, act, ctx),
                    None => true,
                };
                // the field is done: letters after that key are for the window
                s.fielded &= !typing || s.typing();
                stays
            }
            egui::Event::Text(text) if !s.fielded && !ctx.input(|i| i.modifiers.alt) => {
                s.letters(text);
                true
            }
            _ => true,
        }
    }

    /// Does `act`. False when the window closes.
    fn settings_do(&mut self, s: &mut Settings, act: Act, ctx: &egui::Context) -> bool {
        let leaving = matches!(act, Act::Leave);
        if !leaving {
            (s.asked, s.said) = (None, None);
        }
        // a click elsewhere: what is typed counts, or stays there with its reason
        let settled = match &act {
            Act::Leave | Act::Cancel => true,
            Act::Type(row, _) if s.typed_at(At::Row(row.key)) => true,
            Act::Own(Do::Type(spot, _)) if s.typed_at(At::Own(*spot)) => true,
            // what was typed there goes with it
            Act::Own(Do::Drop(Spot::Swatch(k))) if s.typed_at(At::Own(Spot::Hex(k))) => {
                s.typed = None;
                true
            }
            Act::Own(Do::Drop(Spot::Folder(n))) if s.typed_at(At::Own(Spot::Folder(*n))) => {
                s.typed = None;
                true
            }
            _ => self.settings_settle(s, ctx),
        };
        match act {
            Act::Go(at) => {
                if settled {
                    (s.at, s.follow, s.list) = (at, true, None);
                }
            }
            Act::Set(row, value) => {
                (s.at, s.list) = (At::Row(row.key), None);
                if s.typed_at(s.at) {
                    s.typed = None;
                }
                let step = s.draft.set(row, value);
                self.settings_step(s, step, ctx);
            }
            Act::Type(row, all) => {
                s.at = At::Row(row.key);
                if !s.typed_at(s.at) {
                    s.typed = Some(Typed {
                        at: s.at,
                        text: field_text(row, s.draft.value(row).as_ref()),
                        why: None,
                    });
                }
                if all {
                    s.caret = Some((field_id(s.at), true));
                }
            }
            Act::List(row) => {
                let open = s.list.is_some() && s.at == At::Row(row.key);
                s.at = At::Row(row.key);
                s.list = (!open).then(|| s.chosen(row).unwrap_or(0));
                s.follow = true;
            }
            Act::Door(row, door) => {
                s.at = At::Row(row.key);
                self.settings_door(s, row, door, ctx);
            }
            Act::Own(act) => {
                if settled {
                    self.settings_own(s, act, ctx);
                }
            }
            Act::Page(page) => {
                s.own_shut();
                s.search.clear();
                (s.page, s.at, s.row) = (page, At::Pages, None);
                (s.only, s.list) = (false, None);
            }
            Act::Only => {
                s.only = !s.only;
                s.at = At::Only;
            }
            Act::Defaults(button) => self.settings_defaults(s, button, ctx),
            Act::Leave => return self.settings_leave(s, ctx),
            Act::Cancel => {
                self.settings_cancel(s, ctx);
                return false;
            }
            Act::Save if !settled => {
                if let Some(t) = &s.typed {
                    (s.at, s.follow) = (t.at, true);
                }
            }
            Act::Save if s.half_made() => {}
            Act::Save => return self.settings_save(s, ctx),
        }
        true
    }

    /// What is typed counts now; false when it is refused, and its field says why.
    fn settings_settle(&mut self, s: &mut Settings, ctx: &egui::Context) -> bool {
        let Some(t) = s.typed.as_ref() else {
            return true;
        };
        let row = match t.at {
            At::Row(key) => row_of(key),
            At::Own(spot) => {
                let text = t.text.clone();
                return self.settle_own(s, spot, &text, ctx);
            }
            _ => None,
        };
        let Some(row) = row else {
            return true;
        };
        let now = s.draft.value(row);
        if t.text == field_text(row, now.as_ref()) {
            s.typed = None;
            return true;
        }
        match s.draft.type_in(row, &t.text) {
            Ok(step) => {
                s.typed = None;
                self.settings_step(s, Ok(step), ctx);
                true
            }
            Err(why) => {
                if let Some(t) = s.typed.as_mut() {
                    t.why = Some(format!("{}: {why}", row.name));
                }
                false
            }
        }
    }

    /// A step of the draft in the running window, or why there is none.
    fn settings_step(&mut self, s: &mut Settings, step: Result<Step, String>, ctx: &egui::Context) {
        match step {
            Ok(step) => {
                for row in &step.rows {
                    if !s.touched.iter().any(|r| r.key == row.key) {
                        s.touched.push(row);
                    }
                }
                self.settings_to(&step.rows, &step.config, ctx);
                (s.now, s.own.stale) = (step.config, true);
            }
            Err(why) => s.say(why, true),
        }
    }

    /// blik's own values for what is in sight, or for everything. What the user has made stays: it is behind the doors.
    fn settings_defaults(&mut self, s: &mut Settings, button: Button, ctx: &egui::Context) {
        s.at = At::Button(button);
        let rows: Vec<_> = match button {
            Button::AllDefaults => pages::all()
                .map(|p| p.row)
                .filter(|r| r.is_here(VIDEOS))
                .collect(),
            _ => s.order(),
        };
        let before = s.draft.unsaved();
        let step = s.draft.defaults(rows.into_iter().filter(|r| !is_door(r)));
        let none = step.as_ref().is_ok_and(|step| step.rows.is_empty());
        self.settings_step(s, step, ctx);
        if none && s.draft.unsaved() == before {
            s.say("These settings are at their defaults already", false);
        }
    }

    /// `Esc` on the window, a click beside it, `Ctrl+,` again: changes are not lost by one of them.
    fn settings_leave(&mut self, s: &mut Settings, ctx: &egui::Context) -> bool {
        if s.draft.unsaved() > 0 && s.asked != Some(Asked::Esc) {
            (s.asked, s.said) = (Some(Asked::Esc), None);
            return true;
        }
        self.settings_cancel(s, ctx);
        false
    }

    fn settings_cancel(&mut self, s: &mut Settings, ctx: &egui::Context) {
        let n = s.draft.unsaved();
        s.draft.take_back();
        let rows = std::mem::take(&mut s.touched);
        self.settings_to(&rows, &s.before, ctx);
        if n > 0 {
            self.status = Some(format!("settings: {} discarded", changes(n)));
        }
        if self.verbose {
            println!("blik: settings closed, {n} discarded");
        }
    }

    /// Writes the changes and closes; false then.
    fn settings_save(&mut self, s: &mut Settings, ctx: &egui::Context) -> bool {
        let n = s.draft.unsaved();
        if n > 0 {
            let rows = pages::all().map(|p| p.row);
            let later = rows
                .filter(|r| r.next_start && s.draft.is_changed(r))
                .count();
            let folders = s.draft.folders_changed();
            let state = blik_core::config::targets_state_file();
            match s.draft.save_over(state.as_deref()) {
                Ok(step) => {
                    self.settings_step(s, Ok(step), ctx);
                    for n in folders.into_iter().map(|n| usize::from(n) - 1) {
                        // the file has them: nothing to ask about at the end
                        self.targets_loaded[n].clone_from(&self.targets[n]);
                    }
                }
                Err(e) => {
                    let why = e
                        .split_once(" is not written: ")
                        .map_or(e.as_str(), |(_, w)| w);
                    let your = if n == 1 {
                        "change works"
                    } else {
                        "changes work"
                    };
                    s.say(
                        format!("Not saved: {why}. Your {n} {your} until blik closes."),
                        true,
                    );
                    return true;
                }
            }
            let what = if n == 1 { "setting" } else { "settings" };
            let from = match later {
                0 => String::new(),
                m if m == n => ", after a restart".to_string(),
                m => format!(", {m} of them after a restart"),
            };
            self.status = Some(format!("{n} {what} saved{from}"));
        }
        if self.verbose {
            println!("blik: settings saved {n}");
        }
        false
    }

    /// blik is asked to close while changes are not saved: true when that waits for a second try.
    pub(crate) fn settings_hold(&mut self) -> bool {
        let Some(s) = self.settings.as_mut() else {
            return false;
        };
        let holds = s.draft.unsaved() > 0 && s.asked != Some(Asked::Quit);
        if holds {
            (s.asked, s.said, s.typed) = (Some(Asked::Quit), None, None);
        } else {
            // folders that were tried and not saved are no question at the end
            self.targets.clone_from(&s.before.targets);
        }
        holds
    }

    /// Opens what is not one value: the cats, or an editor in the place of the page's rows.
    fn settings_door(
        &mut self,
        s: &mut Settings,
        row: &'static Row,
        door: Door,
        ctx: &egui::Context,
    ) {
        if door != Door::Icon {
            self.settings_editor(s, row, door, ctx);
        } else if blik_core::icon::can_pick() {
            (s.cats, self.cats.pick) = (true, self.icon);
        } else {
            s.say("The icon cannot be changed on this system", true);
        }
    }

    /// The file itself, in the program the user has for texts.
    fn settings_file(&mut self, s: &mut Settings, row: &'static Row) {
        let n = s.draft.unsaved();
        if n > 0 {
            let your = if n == 1 {
                "your change".to_string()
            } else {
                format!("your {n} changes")
            };
            s.say(
                format!(
                    "Save or cancel first: the text editor would open the file without {your}."
                ),
                true,
            );
            return;
        }
        // without a file the template comes first, so that there is something to edit
        let made = s.draft.save().map(drop);
        let file = s.draft.file().map(std::path::Path::to_path_buf);
        let opened = made.and_then(|()| {
            let file = file.ok_or("this system names no folder for settings")?;
            if self.verbose {
                println!("blik: settings editor {}", row.in_file());
            }
            blik_core::open_with::edit_text(&file)
        });
        match opened {
            Ok(()) => s.say(
                format!(
                    "Opened in your text editor: look for {}. blik reads the file at start.",
                    row.in_file()
                ),
                false,
            ),
            Err(e) => s.say(format!("Cannot open a text editor: {e}"), true),
        }
    }

    /// The three cats of the first start over the settings. True when something was done.
    fn settings_cats(&mut self, s: &mut Settings, ctx: &egui::Context) -> bool {
        use blik_core::icon::Icon;
        let (mut keep, mut leave) = (false, false);
        let mut pick = None;
        ctx.input(|i| {
            for (key, icon) in [egui::Key::Num5, egui::Key::Num6, egui::Key::Num7]
                .into_iter()
                .zip(Icon::ALL)
            {
                if i.key_pressed(key) {
                    pick = Some(icon);
                }
            }
            let at = Icon::ALL
                .iter()
                .position(|c| *c == self.cats.pick)
                .unwrap_or(0);
            if i.key_pressed(egui::Key::ArrowRight) {
                pick = Icon::ALL.get(at + 1).copied();
            } else if i.key_pressed(egui::Key::ArrowLeft) {
                pick = at.checked_sub(1).map(|n| Icon::ALL[n]);
            }
            keep = i.key_pressed(egui::Key::Enter);
            leave = i.key_pressed(egui::Key::Escape);
        });
        let shown = style::modal(ctx, self.ui_id("settings_cats"), |ui| {
            egui::Frame::new().inner_margin(style::PAD).show(ui, |ui| {
                let ink = style::text(&self.palette);
                ui.heading(egui::RichText::new("Application icon").color(ink));
                ui.add_space(style::STEP);
                pick = self.cats_row(ui).0.or(pick);
                ui.add_space(style::PAD);
                ui.horizontal(|ui| {
                    keep |= ui
                        .button(format!("Use {}", self.cats.pick.says()))
                        .clicked();
                    ui.add_space(style::PAD);
                    ui.label("Keys 5 to 7 choose, Enter applies, Esc cancels.");
                });
            });
        });
        leave |= shown.backdrop_response.clicked();
        if let Some(icon) = pick {
            self.preview_icon(icon);
        }
        if keep {
            match self.keep_icon(self.cats.pick, ctx) {
                Ok(said) => s.say(said, false),
                Err(e) => s.say(format!("The icon could not be saved: {e}"), true),
            }
        }
        if keep || leave {
            s.cats = false;
        }
        keep || leave || pick.is_some()
    }
}

/// Shift, ctrl, alt and the system's key: a key of their own for egui, and only half of one for blik.
fn only_modifies(key: egui::Key) -> bool {
    use egui::Key as E;
    matches!(
        key,
        E::ShiftLeft
            | E::ShiftRight
            | E::ControlLeft
            | E::ControlRight
            | E::AltLeft
            | E::AltRight
            | E::SuperLeft
            | E::SuperRight
    )
}

impl Settings {
    /// Whether something is typed at `at`, or was refused there.
    fn typed_at(&self, at: At) -> bool {
        self.typed.as_ref().is_some_and(|t| t.at == at)
    }

    /// Back from another program, perhaps the editor: the file as it is now, unless something here is not saved.
    fn look_again(&mut self, ctx: &egui::Context) {
        // a window that was hidden drew nothing without the keyboard: the event tells
        let back = |e: &egui::Event| matches!(e, egui::Event::WindowFocused(true));
        if !ctx.input(|i| i.raw.events.iter().any(back))
            || self.draft.unsaved() > 0
            || self.typed.is_some()
        {
            return;
        }
        match self.draft.again() {
            Ok(draft) => {
                self.themes = draft
                    .themes()
                    .map_or(Vec::new(), |d| blik_core::config::own_themes(&d));
                self.draft = draft;
                (self.now, self.own.stale) = (self.draft.config(), true);
            }
            Err(e) => self.say(
                format!(
                    "config.toml has an error: {e}. Fix it first, nothing can be saved until then."
                ),
                true,
            ),
        }
    }
}

/// What the setting's field begins with: a number with its unit, a text as it is.
fn field_text(row: &Row, value: Option<&Value>) -> String {
    match row.control {
        Control::Number(_) => row.control.words(value),
        c => c.text(value),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Settings {
        let draft = Draft::open(None).unwrap();
        let before = draft.config();
        Settings::new(draft, before, 0)
    }

    fn chord(key: Key) -> KeyChord {
        KeyChord::new(key, Mods::NONE)
    }

    /// Keys that move or change a setting: what the window does with them, without blik behind it.
    fn press(s: &mut Settings, keys: &[Key]) {
        for key in keys {
            match s.key(&chord(*key), false) {
                Some(Act::Go(at)) => (s.at, s.list) = (at, None),
                Some(Act::Page(n)) => (s.page, s.row) = (n, None),
                Some(Act::Set(row, value)) => {
                    s.list = None;
                    s.draft.set(row, value).unwrap();
                }
                Some(Act::List(row)) => s.list = Some(s.chosen(row).unwrap_or(0)),
                Some(other) => panic!("{other:?}"),
                None => {}
            }
            s.in_sight();
        }
    }

    /// The changes, and what the row with the keys says.
    fn now(s: &Settings) -> (usize, String) {
        let At::Row(key) = s.at else {
            panic!("{:?}", s.at)
        };
        (s.draft.unsaved(), s.words(row_of(key).unwrap()))
    }

    #[test]
    fn tab_goes_through_every_part_and_back() {
        let mut s = open();
        let mut there = Vec::new();
        for _ in 0..8 {
            press(&mut s, &[Key::Tab]);
            there.push(s.at);
        }
        assert_eq!(there[0], At::Row("ui.theme"));
        assert_eq!(there[4], At::Button(Button::Save));
        assert_eq!(there[5..], [At::Search, At::Only, At::Pages]);
        for at in there.iter().rev().skip(1) {
            s.at = s.part(false);
            assert_eq!(s.at, *at);
        }
    }

    #[test]
    fn a_row_keeps_the_keys_until_the_page_changes() {
        let mut s = open();
        press(&mut s, &[Key::Right, Key::Down, Key::Down, Key::Tab]);
        press(&mut s, &[Key::Up]);
        // up from the buttons: the last row; back from the pages: the one that was left
        let last = s.order().last().unwrap().key;
        assert_eq!(s.at, At::Row(last));
        s.at = At::Pages;
        press(&mut s, &[Key::Right]);
        assert_eq!(s.at, At::Row(last));
        s.at = At::Pages;
        press(&mut s, &[Key::Down, Key::Up, Key::Right]);
        assert_eq!(s.at, At::Row("ui.theme"));
    }

    #[test]
    fn a_step_stops_at_the_end_and_a_letter_jumps_in_a_list() {
        let mut s = open();
        press(&mut s, &[Key::Right, Key::Left]);
        assert_eq!(now(&s), (0, "Dark".to_string()));
        press(&mut s, &[Key::Right; 9]);
        assert_eq!(now(&s), (1, "High contrast".to_string()));
        press(&mut s, &[Key::Enter]);
        assert_eq!(s.list, Some(3));
        press(&mut s, &[Key::Char('b')]);
        assert_eq!(s.list, Some(1));
        press(&mut s, &[Key::Enter]);
        assert_eq!(s.list, None);
        assert_eq!(now(&s), (1, "Black, for OLED screens".to_string()));
        press(&mut s, &[Key::Delete]);
        assert_eq!(now(&s), (0, "Dark".to_string()));
    }

    /// A key that is held down moves; it never saves, closes, or turns a switch again and again.
    #[test]
    fn a_held_key_moves_and_does_nothing_else() {
        let mut s = open();
        let mut save = chord(Key::Char('s'));
        save.mods.ctrl = true;
        assert_eq!(s.key(&save, false), Some(Act::Save));
        assert_eq!(s.key(&save, true), None);
        assert_eq!(s.key(&chord(Key::Esc), true), None);
        s.at = At::Row("view.picture_strip");
        assert_eq!(s.key(&chord(Key::Space), true), None);
        let turned = s.key(&chord(Key::Space), false);
        assert!(matches!(turned, Some(Act::Set(..))), "{turned:?}");
        let moved = s.key(&chord(Key::Down), true);
        assert!(matches!(moved, Some(Act::Go(_))), "{moved:?}");
    }

    /// No field has egui's focus in the frame that begins a text: its letters are kept all the same.
    #[test]
    fn a_letter_begins_the_search_and_a_digit_a_number() {
        let mut s = open();
        s.letters("a");
        s.letters("b");
        assert_eq!((s.at, s.search.as_str()), (At::Search, "ab"));
        assert_eq!(s.key(&chord(Key::Backspace), false), None);
        assert_eq!(s.search, "a");
        let mut s = open();
        s.page = page_of("view.slideshow_secs").unwrap();
        s.at = At::Row("view.slideshow_secs");
        s.letters("1");
        s.letters("2");
        assert_eq!(s.typed.as_ref().unwrap().text, "12");
        assert!(s.typing() && s.search.is_empty());
        // on a switch it is a letter like any other
        s.typed = None;
        s.at = At::Row("view.slideshow_loop");
        s.letters("1");
        assert_eq!((s.at, s.search.as_str()), (At::Search, "1"));
    }

    #[test]
    fn the_line_says_how_many_and_what_comes_next() {
        let mut s = open();
        s.asked = Some(Asked::Esc);
        assert_eq!(s.line_said().0, "");
        let change = |s: &mut Settings, key: &str, to: &str| {
            s.draft.set(row_of(key).unwrap(), Some(to.into())).unwrap();
            s.line_said()
        };
        let one = change(&mut s, "view.sort", "size");
        let words = "1 change is not saved. Press Esc again to discard it.";
        assert_eq!(one, (words.to_string(), true));
        s.asked = Some(Asked::Quit);
        let two = change(&mut s, "ui.theme", "grey");
        let words = "2 changes are not saved. Close blik again to discard them.";
        assert_eq!(two, (words.to_string(), true));
        s.asked = None;
        s.at = At::Row("view.sort");
        assert_eq!(s.line_said(), ("[view] sort".to_string(), false));
    }

    #[test]
    fn only_what_is_not_the_default_comes_from_all_pages() {
        let mut s = open();
        s.only = true;
        let none: Vec<_> = s.order().iter().map(|r| r.key).collect();
        assert_eq!(none, [""; 0]);
        let row = |key| row_of(key).unwrap();
        s.draft.set(row("view.sort"), Some("size".into())).unwrap();
        let less = Some(Value::Integer(64));
        s.draft.set(row("perf.cache_mb"), less).unwrap();
        let shown = s.shown();
        let shown: Vec<_> = shown.iter().map(|(h, r)| (&**h, r[0].key)).collect();
        let want = [
            ("Pictures: Sorting", "view.sort"),
            ("Performance: Memory", "perf.cache_mb"),
        ];
        assert_eq!(shown, want);
    }
}
