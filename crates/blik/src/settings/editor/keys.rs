//! All keys (`[keys.*]`): what blik can do in each place, with the keys for it. A key is changed by pressing the new one.

use super::*;
use blik_core::config::draft::KeyTo;
use blik_core::input::{Keymap, MPV_VIDEO_KEYS};
use blik_core::palette;
use std::collections::{HashMap, HashSet};

/// A command with its keys in one place.
struct Line {
    mode: Mode,
    cmd: Command,
    name: String,
    chips: Vec<Chip>,
    /// The arrow has something to give back.
    own: bool,
    /// Changed and not saved.
    changed: bool,
}

#[derive(Clone, Copy)]
struct Chip {
    chord: KeyChord,
    own: bool,
    /// The picture's key, which counts in compare and in the collage as well: it is changed there.
    lent: bool,
}

/// What stands under a command, and waits for an answer.
pub(super) enum Ask {
    /// The next key is the new one, in the place of `instead` where there is one.
    Wait {
        mode: Mode,
        cmd: Command,
        instead: Option<KeyChord>,
    },
    /// A key was clicked.
    Chip {
        mode: Mode,
        cmd: Command,
        chord: KeyChord,
        lent: bool,
    },
    /// The new key does something else now.
    Taken {
        mode: Mode,
        cmd: Command,
        instead: Option<KeyChord>,
        chord: KeyChord,
        says: String,
    },
}

impl Ask {
    fn row(&self) -> (Mode, Command) {
        match self {
            Ask::Wait { mode, cmd, .. }
            | Ask::Chip { mode, cmd, .. }
            | Ask::Taken { mode, cmd, .. } => (*mode, *cmd),
        }
    }

    /// Where the keys go when it ends without an answer.
    pub(super) fn from(&self) -> Spot {
        let (mode, cmd) = self.row();
        match self {
            Ask::Chip { chord, .. }
            | Ask::Wait {
                instead: Some(chord),
                ..
            }
            | Ask::Taken {
                instead: Some(chord),
                ..
            } => Spot::Chip(mode, cmd, *chord),
            _ => Spot::Plus(mode, cmd),
        }
    }

    pub(super) fn waits(&self) -> bool {
        matches!(self, Ask::Wait { .. })
    }

    pub(super) fn is_loud(&self) -> bool {
        !matches!(self, Ask::Chip { .. })
    }

    pub(super) fn line(&self) -> String {
        let (mode, cmd) = self.row();
        match self {
            Ask::Wait { .. } => format!("{}: the key you press now", capital(cmd.phrase())),
            Ask::Chip { .. } => format!("[keys.{}] {}", mode.name(), cmd.name()),
            Ask::Taken { chord, .. } => format!("{} is in use", chord.config_name()),
        }
    }
}

pub(in crate::settings) struct Keys {
    pub(super) place: Mode,
    pub(super) ask: Option<Ask>,
    /// The key profile blik was started with: it lies over the user's own keys.
    pub(super) profile: Option<&'static str>,
    groups: Vec<(String, Vec<Line>)>,
    /// What they were made for.
    made: Option<(Mode, String)>,
}

impl Keys {
    pub(super) fn new() -> Keys {
        Keys {
            place: Mode::Viewer,
            ask: None,
            profile: None,
            groups: Vec::new(),
            made: None,
        }
    }

    /// A key or a click elsewhere ends a question; the answers to it do that themselves.
    pub(super) fn ask_ends(&mut self, act: Do) {
        let answers = matches!(
            act,
            Do::Press(
                Spot::Other
                    | Spot::Away
                    | Spot::There
                    | Spot::Take
                    | Spot::Different
                    | Spot::Chip(..)
            )
        );
        if !answers {
            self.ask = None;
        }
    }
}

/// The places keys count in, as this build has them.
fn places() -> Vec<Mode> {
    let here = |m: &Mode| VIDEOS || !matches!(m, Mode::Video | Mode::Tiles);
    Mode::ALL.into_iter().filter(here).collect()
}

pub(super) fn place_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Viewer => "Picture",
        Mode::Grid => "Grid",
        Mode::Tree => "Folders",
        Mode::Compare => "Compare",
        Mode::Collage => "Collage",
        Mode::Video => "Video",
        Mode::Tiles => "Video tiles",
    }
}

/// What is special about the keys of a place.
fn place_says(mode: Mode) -> &'static str {
    match mode {
        Mode::Viewer | Mode::Grid => "",
        Mode::Tree => "They count while the folder tree has the keys.",
        Mode::Compare | Mode::Collage => {
            "The dim keys are the picture's, which count here too. They are changed there."
        }
        Mode::Video | Mode::Tiles => "Every other key is mpv's.",
    }
}

/// The commands of `modes` with their keys, by groups. `query` picks among them: words of the name, or a key.
fn list(
    now: &Keymap,
    changed: &[(Mode, KeyChord, Option<Command>)],
    modes: &[Mode],
    query: &str,
) -> Vec<(String, Vec<Line>)> {
    let first = Keymap::defaults();
    let all = Command::all();
    let query = query.trim();
    let key = query.to_lowercase();
    let mut out: Vec<(String, Vec<Line>)> = Vec::new();
    for &mode in modes {
        let mut chips: HashMap<&str, Vec<Chip>> = HashMap::new();
        for (chord, cmd) in now.chords(mode) {
            let here = now.own(mode, &chord);
            chips.entry(cmd.name()).or_default().push(Chip {
                chord,
                own: here.is_some() && here != first.own(mode, &chord),
                lent: here.is_none(),
            });
        }
        // both lose or win: the one that had the key at first and the one that has it now
        let mut own = HashSet::new();
        for (keys, others) in [(&first, now), (now, &first)] {
            for (chord, _) in keys.chords(mode) {
                let (a, b) = (keys.own(mode, &chord), others.own(mode, &chord));
                if a != b {
                    own.extend([a, b].into_iter().flatten().map(Command::name));
                }
            }
        }
        let mut new = HashSet::new();
        for (_, chord, was) in changed.iter().filter(|(m, ..)| *m == mode) {
            new.extend(
                [*was, now.own(mode, chord)]
                    .into_iter()
                    .flatten()
                    .map(Command::name),
            );
        }
        for group in Command::GROUPS {
            let mut lines = Vec::new();
            for &cmd in all.iter().filter(|c| c.group() == group) {
                let mut chips = chips.remove(cmd.name()).unwrap_or_default();
                let own = own.contains(cmd.name());
                if chips.is_empty() && !own && !palette::acts_in(cmd, mode, VIDEOS) {
                    continue;
                }
                if !query.is_empty() {
                    // the picture's own line says it already
                    let twice = matches!(mode, Mode::Compare | Mode::Collage)
                        && chips.iter().all(|c| c.lent)
                        && palette::acts_in(cmd, Mode::Viewer, VIDEOS);
                    let hit = chips.iter().any(|c| c.chord.config_name() == key)
                        || palette::matches(query, &palette::Row::new(cmd, String::new()));
                    if twice || !hit {
                        continue;
                    }
                }
                chips.sort_by_key(|c| (c.own, c.lent));
                lines.push(Line {
                    mode,
                    cmd,
                    name: capital(cmd.phrase()),
                    chips,
                    own,
                    changed: new.contains(cmd.name()),
                });
            }
            if !lines.is_empty() {
                let group = capital(group);
                let head = if query.is_empty() {
                    group
                } else {
                    format!("{}: {group}", place_name(mode))
                };
                out.push((head, lines));
            }
        }
    }
    out
}

/// `a, b and c`.
fn listed(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// What `chord` does in `mode` already, when that is not `cmd`: the words for it, or nothing.
fn taken(now: &Keymap, mode: Mode, cmd: Command, chord: &KeyChord) -> Option<String> {
    let key = chord.config_name();
    if let Some(has) = now.lookup(mode, chord) {
        if has == cmd {
            return None;
        }
        let left = now.chords(mode).into_iter();
        let left = left.filter(|(k, c)| *c == has && k != chord);
        let left: Vec<String> = left.map(|(k, _)| k.config_name()).collect();
        let keeps = if left.is_empty() {
            "That one would have no key.".to_string()
        } else {
            format!("That one would keep {}.", listed(&left))
        };
        let name = capital(has.phrase());
        return Some(format!("{key} is a key of \"{name}\". {keeps}"));
    }
    if !matches!(mode, Mode::Video | Mode::Tiles) {
        return None;
    }
    let mut mpvs = MPV_VIDEO_KEYS.iter();
    let is = |k: &&str| k.parse::<KeyChord>().is_ok_and(|k| k == *chord);
    let (_, what) = mpvs.find(|(keys, _)| keys.iter().any(is))?;
    Some(format!(
        "{key} is mpv's: \"{what}\". It would not get there any more."
    ))
}

impl Settings {
    fn key_row(&self, mode: Mode, cmd: Command) -> Option<&Line> {
        let all = self.own.keys.groups.iter().flat_map(|(_, l)| l);
        all.into_iter().find(|l| l.mode == mode && l.cmd == cmd)
    }

    /// The first key of `cmd`, for a sentence: the picture's, else any other place's.
    pub(super) fn key_of(&self, cmd: Command) -> Option<String> {
        let of = |m: Mode| {
            let all = self.now.keymap.chords(m).into_iter();
            all.into_iter()
                .find(|(_, c)| *c == cmd)
                .map(|(k, _)| k.config_name())
        };
        Mode::ALL.into_iter().find_map(of)
    }

    pub(super) fn key_lines(&self) -> Vec<Vec<Spot>> {
        let keys = &self.own.keys;
        let mut out = Vec::new();
        if self.search.trim().is_empty() {
            out.push(vec![Spot::Place]);
        }
        for l in keys.groups.iter().flat_map(|(_, l)| l) {
            let chip = |c: &Chip| Spot::Chip(l.mode, l.cmd, c.chord);
            let mut line: Vec<Spot> = l.chips.iter().map(chip).collect();
            line.push(Spot::Plus(l.mode, l.cmd));
            if l.own {
                line.push(Spot::Again(l.mode, l.cmd));
            }
            out.push(line);
            if let Some(ask) = keys.ask.as_ref().filter(|a| a.row() == (l.mode, l.cmd)) {
                match ask {
                    Ask::Chip { lent: true, .. } => out.push(vec![Spot::There]),
                    Ask::Chip { .. } => out.push(vec![Spot::Other, Spot::Away]),
                    Ask::Taken { .. } => out.push(vec![Spot::Take, Spot::Different]),
                    Ask::Wait { .. } => {}
                }
            }
        }
        out
    }

    /// The rows for what counts now.
    pub(super) fn keys_fresh(&mut self) {
        let made = (self.own.keys.place, self.search.trim().to_string());
        if !self.own.stale && self.own.keys.made.as_ref() == Some(&made) {
            return;
        }
        let one = [made.0];
        let all = places();
        let modes = if made.1.is_empty() { &one[..] } else { &all };
        let changed = self.draft.keys_changed();
        self.own.keys.groups = list(&self.now.keymap, &changed, modes, &made.1);
        self.own.keys.made = Some(made);
    }

    /// After a search: the place of the command that has the keys.
    pub(super) fn keys_place(&mut self) {
        if let At::Own(Spot::Chip(m, ..) | Spot::Plus(m, _) | Spot::Again(m, _)) = self.at {
            self.own.keys.place = m;
        }
    }

    pub(super) fn place_by(&mut self, by: i32) {
        let all = places();
        let at = all.iter().position(|m| *m == self.own.keys.place);
        let to = at.unwrap_or(0) as i32 + by;
        if let Some(mode) = usize::try_from(to).ok().and_then(|n| all.get(n)) {
            self.own.keys.place = *mode;
        }
    }

    /// The keys of a command in words.
    pub(super) fn keys_say(&self, mode: Mode, cmd: Command) -> String {
        let row = self.key_row(mode, cmd);
        let all = row.into_iter().flat_map(|l| &l.chips);
        let all: Vec<String> = all.map(|c| c.chord.config_name()).collect();
        listed(&all)
    }

    pub(super) fn key_marks(&self, mode: Mode, cmd: Command) -> (bool, bool) {
        self.key_row(mode, cmd)
            .map_or((false, false), |l| (l.own, l.changed))
    }

    /// A press on a key or on an answer.
    pub(super) fn key_press(&mut self, spot: Spot) -> Option<Result<Step, String>> {
        match spot {
            Spot::Chip(mode, cmd, chord) => {
                let old = self.own.keys.ask.take();
                let again = matches!(old, Some(Ask::Chip { chord: k, .. }) if k == chord);
                let row = self.key_row(mode, cmd);
                let chip = row.and_then(|l| l.chips.iter().find(|c| c.chord == chord));
                let lent = chip.is_some_and(|c| c.lent);
                if !again {
                    self.own.keys.ask = Some(Ask::Chip {
                        mode,
                        cmd,
                        chord,
                        lent,
                    });
                    self.at = At::Own(if lent { Spot::There } else { Spot::Other });
                }
            }
            Spot::Plus(mode, cmd) => {
                self.own.keys.ask = Some(Ask::Wait {
                    mode,
                    cmd,
                    instead: None,
                });
            }
            Spot::Again(..) => return self.key_drop(spot),
            _ => {
                let ask = self.own.keys.ask.take()?;
                let (mode, cmd) = ask.row();
                self.at = At::Own(Spot::Plus(mode, cmd));
                match (spot, ask) {
                    (Spot::Other, Ask::Chip { chord, .. }) => {
                        self.own.keys.ask = Some(Ask::Wait {
                            mode,
                            cmd,
                            instead: Some(chord),
                        });
                    }
                    (Spot::Away, Ask::Chip { chord, .. }) => {
                        return self.key_drop(Spot::Chip(mode, cmd, chord));
                    }
                    (Spot::There, Ask::Chip { chord, .. }) => {
                        self.own.keys.place = Mode::Viewer;
                        self.search.clear();
                        self.at = At::Own(Spot::Chip(Mode::Viewer, cmd, chord));
                    }
                    (Spot::Take, Ask::Taken { instead, chord, .. }) => {
                        return Some(self.key_give(mode, cmd, instead, chord));
                    }
                    (Spot::Different, Ask::Taken { instead, .. }) => {
                        self.own.keys.ask = Some(Ask::Wait { mode, cmd, instead });
                    }
                    _ => {}
                }
            }
        }
        None
    }

    fn key_give(
        &mut self,
        mode: Mode,
        cmd: Command,
        instead: Option<KeyChord>,
        chord: KeyChord,
    ) -> Result<Step, String> {
        let mut all: Vec<_> = instead
            .map(|old| (mode, old, KeyTo::Nothing))
            .into_iter()
            .collect();
        all.push((mode, chord, KeyTo::Does(cmd)));
        let step = self.draft.set_keys(&all)?;
        self.at = At::Own(Spot::Chip(mode, cmd, chord));
        Ok(step)
    }

    /// `Delete`: this key goes; on the plus and the arrow all keys of the command are its first ones again.
    pub(super) fn key_drop(&mut self, spot: Spot) -> Option<Result<Step, String>> {
        self.own.keys.ask = None;
        match spot {
            Spot::Chip(mode, cmd, chord) => {
                self.at = At::Own(Spot::Plus(mode, cmd));
                if self.now.keymap.own(mode, &chord).is_none() {
                    self.say("That key is the picture's: it is changed there", true);
                    return None;
                }
                Some(self.draft.set_keys(&[(mode, chord, KeyTo::Nothing)]))
            }
            Spot::Plus(mode, cmd) | Spot::Again(mode, cmd) => {
                self.at = At::Own(Spot::Plus(mode, cmd));
                let (now, first) = (&self.now.keymap, Keymap::defaults());
                let of = |keys: &Keymap| {
                    let all = keys.chords(mode).into_iter();
                    let all = all.filter(|(k, _)| keys.own(mode, k) == Some(cmd));
                    all.map(|(k, _)| k).collect::<Vec<_>>()
                };
                let all = of(now).into_iter().chain(of(&first));
                let all: Vec<_> = all.map(|k| (mode, k, KeyTo::First)).collect();
                Some(self.draft.set_keys(&all))
            }
            _ => None,
        }
    }

    /// The new key was pressed.
    pub(in crate::settings) fn key_pressed(
        &mut self,
        mut chord: KeyChord,
    ) -> Option<Result<Step, String>> {
        self.said = None;
        if chord.key == Key::Esc && chord.mods == Mods::NONE {
            self.at = At::Own(self.own.keys.ask.take()?.from());
            return None;
        }
        // with shift on one keyboard and without it on another: `Keymap::lookup` knows both by the plain one
        if chord.key == Key::Plus {
            chord.mods.shift = false;
        }
        if chord.mods.super_ || !chord.key.is_sent() {
            self.no_key(&chord.config_name());
            return None;
        }
        let Some(Ask::Wait { mode, cmd, instead }) = self.own.keys.ask.take() else {
            return None;
        };
        let now = &self.now.keymap;
        if now.own(mode, &chord) == Some(cmd) {
            self.at = At::Own(Spot::Chip(mode, cmd, chord));
            if instead != Some(chord) {
                self.say(format!("{} does that already", chord.config_name()), false);
            }
            return None;
        }
        if let Some(says) = taken(now, mode, cmd, &chord) {
            self.own.keys.ask = Some(Ask::Taken {
                mode,
                cmd,
                instead,
                chord,
                says,
            });
            (self.at, self.follow) = (At::Own(Spot::Take), true);
            return None;
        }
        Some(self.key_give(mode, cmd, instead, chord))
    }

    /// Whether the next key is the new one.
    pub(in crate::settings) fn waits(&self) -> bool {
        self.own.keys.ask.as_ref().is_some_and(Ask::waits)
    }

    /// `key` was pressed for it, and blik never hears of that one while a picture is open.
    pub(in crate::settings) fn no_key(&mut self, key: &str) {
        let words = format!("{key} does not come to blik: press another one, or Esc");
        self.say(words, true);
    }

    pub(super) fn paint_keys(&mut self, ui: &mut egui::Ui, d: &mut Drawing) {
        let searching = !self.search.trim().is_empty();
        if !searching {
            self.paint_places(ui, d);
        }
        if let Some(profile) = self.own.keys.profile {
            let words = format!(
                "blik was started with --keys={profile}: its keys lie over these until blik ends."
            );
            sentence(ui, d, &words);
        }
        if self.own.keys.groups.is_empty() {
            let words = format!(
                "No key and no command is called \"{}\". Esc shows them all again.",
                self.search.trim()
            );
            ui.add_space(20.0);
            sentence(ui, d, &words);
        }
        let sign = ui
            .painter()
            .layout_no_wrap("0".into(), style::mono(style::SUB), d.text);
        let sign = sign.size().x;
        let groups = std::mem::take(&mut self.own.keys.groups);
        for (n, (head, lines)) in groups.iter().enumerate() {
            heading(ui, d, head, n == 0);
            for line in lines {
                self.paint_line(ui, d, line, sign);
            }
        }
        self.own.keys.groups = groups;
    }

    fn paint_places(&self, ui: &mut egui::Ui, d: &mut Drawing) {
        let across = across(ui);
        let (left, right) = (across.min + 21.0, across.max - GAP);
        let label = "While you see";
        let all = places();
        let names: Vec<&str> = all.iter().map(|m| place_name(*m)).collect();
        let label_w = wide(ui, label, style::SUB) + 12.0;
        let names_w: f32 = names.iter().map(|w| wide(ui, w, style::BODY) + 24.0).sum();
        let below = left + label_w + names_w > right;
        let top = ui.next_widget_position().y + 2.0;
        let words = Rect::from_min_size(
            pos2(left, top),
            vec2(label_w, if below { 20.0 } else { FIELD_H }),
        );
        d.put(ui, words, label, style::prop(style::SUB), d.dim);
        let at = if below {
            pos2(left, words.bottom())
        } else {
            pos2(words.right(), top)
        };
        let chosen = all.iter().position(|m| *m == self.own.keys.place);
        let to = |n: usize| Do::Place(all[n]);
        let most = right - at.x;
        let place = self.own_parts(
            ui,
            d,
            at,
            most,
            Spot::Place,
            &names,
            chosen.unwrap_or(0),
            to,
        );
        if self.follow && self.at == At::Own(Spot::Place) {
            let none = egui::style::ScrollAnimation::none();
            ui.scroll_to_rect_animation(place.expand(12.0), None, none);
        }
        ui.add_space(place.bottom() - top + 6.0);
        let says_it = place_says(self.own.keys.place);
        if !says_it.is_empty() {
            sentence(ui, d, says_it);
        }
    }

    /// A command: its name, its keys, and what is asked about one of them.
    fn paint_line(&mut self, ui: &mut egui::Ui, d: &mut Drawing, l: &Line, sign: f32) {
        enum Part {
            Chip(Chip),
            Plus,
            Wait,
            Hint,
            New(KeyChord),
        }
        const HIGH: f32 = 24.0;
        let room = across(ui).span() - 21.0 - GAP;
        let ask = self.own.keys.ask.take();
        let on = ask.as_ref().filter(|a| a.row() == (l.mode, l.cmd));
        let mut parts: Vec<Part> = l.chips.iter().map(|c| Part::Chip(*c)).collect();
        match on {
            Some(Ask::Wait { .. }) => parts.extend([Part::Wait, Part::Hint]),
            Some(Ask::Taken { chord, .. }) => parts.push(Part::New(*chord)),
            _ => parts.push(Part::Plus),
        }
        let chip_w = |c: &KeyChord| sign * c.config_name().chars().count() as f32 + 18.0;
        let (press, hint) = ("Press the new key", "Esc: as it was");
        let widths: Vec<f32> = parts
            .iter()
            .map(|p| match p {
                Part::Chip(c) => chip_w(&c.chord),
                Part::New(c) => chip_w(c),
                Part::Plus => 28.0,
                Part::Wait => wide(ui, press, style::BODY) + 26.0,
                Part::Hint => wide(ui, hint, style::SUB),
            })
            .collect();
        let name_w = wide(ui, &l.name, style::BODY);
        // the arrow has its place at the right end, also while there is none
        let arrow = BACK + GAP;
        let most = if d.narrow {
            room - arrow
        } else {
            (room - arrow - name_w - 2.0 * GAP).max(room * 0.4)
        };
        let (at, lines) = flow(&widths, GAP, most);
        let chips_h = lines.len() as f32 * (HIGH + 6.0) - 6.0;
        let line_h = if d.narrow {
            32.0 + chips_h + 8.0
        } else {
            (chips_h + 14.0).max(44.0)
        };
        let answers: &[(Spot, &str, Face)] = match on {
            Some(Ask::Chip { lent: true, .. }) => &[(Spot::There, "Show it there", Face::Plain)],
            Some(Ask::Chip { .. }) => &[
                (Spot::Other, "Another key for it", Face::Plain),
                (Spot::Away, "Take it away", Face::Plain),
            ],
            Some(Ask::Taken { .. }) => &[
                (Spot::Take, "Take it", Face::Main),
                (Spot::Different, "Another key", Face::Plain),
            ],
            _ => &[],
        };
        let says_it = match on {
            Some(Ask::Chip { chord, lent, .. }) => {
                let place = if *lent { " of the picture" } else { "" };
                format!(
                    "{} is a key{place} for \"{}\".",
                    chord.config_name(),
                    l.name
                )
            }
            Some(Ask::Taken { says, .. }) => says.clone(),
            _ => String::new(),
        };
        let answers_w: f32 = answers
            .iter()
            .map(|(_, w, _)| wide(ui, w, style::BODY) + 24.0 + 10.0)
            .sum();
        let says_w = room - 36.0 - if d.narrow { 0.0 } else { answers_w };
        let galley = ui
            .painter()
            .layout(says_it, style::prop(style::BODY), d.text, says_w);
        let under_h = match (answers.is_empty(), d.narrow) {
            (true, _) => 0.0,
            (_, true) => galley.size().y + GAP + FIELD_H + 24.0,
            _ => galley.size().y.max(FIELD_H) + 24.0,
        };
        let here = on.is_some()
            || matches!(self.at, At::Own(Spot::Chip(m, c, _) | Spot::Plus(m, c) | Spot::Again(m, c)) if (m, c) == (l.mode, l.cmd));
        let changed = l.changed;
        let row = self.own_row(
            ui,
            d,
            (Spot::Plus(l.mode, l.cmd), here, changed),
            line_h + under_h,
        );
        let Some(r) = row else {
            self.own.keys.ask = ask;
            return;
        };
        let (left, right) = (r.left() + 21.0, r.right() - GAP);
        let name_y = if d.narrow { 16.0 } else { 22.0 };
        let name = Rect::from_x_y_ranges(
            left..=if d.narrow { right } else { left + name_w + 1.0 },
            r.top() + name_y - 9.0..=r.top() + name_y + 9.0,
        );
        d.put(ui, name, &l.name, style::prop(style::BODY), d.text);
        d.place(
            ui,
            Spot::Plus(l.mode, l.cmd).name().replace("plus:", "name:"),
            name,
        );
        let top = r.top()
            + if d.narrow {
                32.0
            } else {
                (line_h - chips_h) / 2.0
            };
        for (n, ((line, x), w)) in at.iter().zip(&widths).enumerate() {
            let from = if d.narrow {
                left
            } else {
                right - arrow - lines[*line]
            };
            let at = Rect::from_min_size(
                pos2(from + x, top + *line as f32 * (HIGH + 6.0)),
                vec2(*w, HIGH),
            );
            match &parts[n] {
                Part::Chip(c) => {
                    let spot = Spot::Chip(l.mode, l.cmd, c.chord);
                    let picked = matches!(on, Some(Ask::Chip { chord, .. }) if *chord == c.chord);
                    self.paint_chip(
                        ui,
                        d,
                        at,
                        spot,
                        &c.chord.config_name(),
                        (c.own, c.lent, picked),
                        &l.name,
                    );
                }
                Part::New(chord) => {
                    let edge = Stroke::new(1.0, d.text);
                    ui.painter()
                        .rect(at, 4.0, d.rest, edge, egui::StrokeKind::Inside);
                    let font = style::mono(style::SUB);
                    let centre = egui::Align2::CENTER_CENTER;
                    ui.painter()
                        .text(at.center(), centre, chord.config_name(), font, d.text);
                }
                Part::Plus => {
                    let spot = Spot::Plus(l.mode, l.cmd);
                    let id = Id::unique("settings editor button").with(spot.name());
                    let resp = d.button(ui, at, id, "+", Face::Plain, self.at == At::Own(spot));
                    let words = format!("{}: one more key", l.name);
                    says(&resp, egui::Role::Button, words, None);
                    if resp.clicked() {
                        d.acts.push(Act::Own(Do::Press(spot)));
                    }
                    d.place(ui, spot.name(), at);
                }
                Part::Wait => {
                    ui.painter().rect_filled(at, 4.0, d.selected);
                    let edge = Stroke::new(1.0, d.accent);
                    let corners = [
                        at.left_top(),
                        at.right_top(),
                        at.right_bottom(),
                        at.left_bottom(),
                        at.left_top(),
                    ];
                    let dashes = egui::Shape::dashed_line(&corners, edge, 4.0, 3.0);
                    ui.painter().extend(dashes);
                    let font = style::prop(style::BODY);
                    let centre = egui::Align2::CENTER_CENTER;
                    ui.painter().text(at.center(), centre, press, font, d.text);
                    d.place(ui, "wait", at);
                }
                Part::Hint => {
                    d.put(
                        ui,
                        at.with_max_x(at.right() + 1.0),
                        hint,
                        style::prop(style::SUB),
                        d.dim,
                    );
                }
            }
        }
        if l.own && !matches!(on, Some(Ask::Wait { .. } | Ask::Taken { .. })) {
            let c = pos2(right - BACK / 2.0, top + HIGH / 2.0);
            let words = format!("{}: its keys as at first", l.name);
            self.own_back(ui, d, c, Spot::Again(l.mode, l.cmd), &words);
        }
        if !answers.is_empty() {
            let loud = on.is_some_and(Ask::is_loud);
            let ink = if loud { style::alert(d.p) } else { d.accent };
            let at = under(ui, r, r.top() + line_h, ink);
            let words_at = if d.narrow {
                at.left_top()
            } else {
                pos2(at.left(), at.center().y - galley.size().y / 2.0)
            };
            let mut x = if d.narrow {
                at.left()
            } else {
                at.right() + 10.0 - answers_w
            };
            ui.painter().galley(words_at, galley, d.text);
            let y = if d.narrow {
                at.bottom() - FIELD_H
            } else {
                at.center().y - FIELD_H / 2.0
            };
            for (spot, words, face) in answers {
                let w = wide(ui, words, style::BODY) + 24.0;
                let at = Rect::from_min_size(pos2(x, y), vec2(w, FIELD_H));
                self.own_button(ui, d, at, *spot, words, *face);
                x += w + 10.0;
            }
        }
        self.own.keys.ask = ask;
    }

    #[expect(clippy::too_many_arguments, reason = "one key and how it looks")]
    fn paint_chip(
        &self,
        ui: &egui::Ui,
        d: &mut Drawing,
        at: Rect,
        spot: Spot,
        words: &str,
        (own, lent, picked): (bool, bool, bool),
        name: &str,
    ) {
        let id = Id::unique("settings key").with(spot.name());
        let resp = ui.interact(at, id, Sense::click());
        let edge = match (picked, own) {
            (true, _) => Stroke::new(1.0, d.text),
            (_, true) => Stroke::new(1.0, d.accent),
            _ => d.line,
        };
        let fill = if resp.hovered() { d.hover } else { d.rest };
        ui.painter()
            .rect(at, 4.0, fill, edge, egui::StrokeKind::Inside);
        let ink = if lent { d.faint } else { d.text };
        let (centre, font) = (egui::Align2::CENTER_CENTER, style::mono(style::SUB));
        ui.painter().text(at.center(), centre, words, font, ink);
        d.outline(ui, at, self.at == At::Own(spot));
        let mark = match (own, lent) {
            (true, _) => ", your own",
            (_, true) => ", the picture's",
            _ => "",
        };
        says(
            &resp,
            egui::Role::Button,
            format!("{name}: {words}{mark}"),
            None,
        );
        if resp.clicked() {
            d.acts.push(Act::Own(Do::Press(spot)));
        }
        d.place(ui, spot.name(), at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chord(k: &str) -> KeyChord {
        k.parse().unwrap()
    }

    fn open() -> Settings {
        let draft = Draft::open(None).unwrap();
        let before = draft.config();
        let mut s = Settings::new(draft, before, page_of("keys").unwrap());
        s.own.door = Some(Door::Keys);
        s.own.row = "keys";
        fresh(&mut s);
        s
    }

    fn fresh(s: &mut Settings) {
        s.now = s.draft.config();
        s.own.stale = true;
        s.own_in_sight();
    }

    fn keys(s: &Settings, mode: Mode, cmd: Command) -> Vec<String> {
        let row = s.key_row(mode, cmd).unwrap();
        row.chips.iter().map(|c| c.chord.config_name()).collect()
    }

    #[test]
    fn a_new_key_is_the_next_one_that_is_pressed() {
        let mut s = open();
        let plus = Spot::Plus(Mode::Viewer, Command::Next);
        assert!(s.key_press(plus).is_none() && s.waits());
        assert_eq!(
            s.own_said(),
            ("Next picture: the key you press now".into(), true)
        );
        // what never comes is said, and blik waits on
        assert!(s.key_pressed(chord("super+x")).is_none() && s.waits());
        assert!(s.line_said().0.starts_with("super+x does not come"));
        s.key_pressed(chord("ctrl+alt+y")).unwrap().unwrap();
        fresh(&mut s);
        assert_eq!(
            keys(&s, Mode::Viewer, Command::Next).last().unwrap(),
            "ctrl+alt+y"
        );
        assert_eq!(s.key_marks(Mode::Viewer, Command::Next), (true, true));
        assert_eq!(
            s.at,
            At::Own(Spot::Chip(Mode::Viewer, Command::Next, chord("ctrl+alt+y")))
        );
        // its arrow
        s.key_drop(plus).unwrap().unwrap();
        fresh(&mut s);
        assert_eq!(s.draft.unsaved(), 0);
        assert_eq!(s.key_marks(Mode::Viewer, Command::Next), (false, false));
        // Esc ends it, and is no key
        s.key_press(plus);
        assert!(s.key_pressed(chord("esc")).is_none() && !s.waits());
        assert_eq!((s.at, s.draft.unsaved()), (At::Own(plus), 0));
    }

    #[test]
    fn a_key_in_use_is_asked_about() {
        let mut s = open();
        s.key_press(Spot::Plus(Mode::Viewer, Command::Next));
        assert!(s.key_pressed(chord("k")).is_none());
        let Some(Ask::Taken { says, .. }) = &s.own.keys.ask else {
            panic!("not asked")
        };
        assert_eq!(
            says,
            "k is a key of \"Previous picture\". That one would keep <, h, left and backspace."
        );
        assert_eq!(s.own_said().0, "k is in use");
        assert!(s.key_press(Spot::Different).is_none() && s.waits());
        s.key_pressed(chord("k"));
        s.key_press(Spot::Take).unwrap().unwrap();
        fresh(&mut s);
        assert!(keys(&s, Mode::Viewer, Command::Next).contains(&"k".to_string()));
        assert!(!keys(&s, Mode::Viewer, Command::Prev).contains(&"k".to_string()));
        assert_eq!(s.draft.unsaved(), 1);
        // both have something to give back now
        assert_eq!(s.key_marks(Mode::Viewer, Command::Prev), (true, true));
        s.key_drop(Spot::Again(Mode::Viewer, Command::Prev))
            .unwrap()
            .unwrap();
        fresh(&mut s);
        assert_eq!(s.draft.unsaved(), 0);
        // the last key of a command, and one of mpv's
        let now = &s.now.keymap;
        let said = taken(now, Mode::Viewer, Command::Next, &chord("f")).unwrap();
        assert!(said.ends_with("That one would have no key."), "{said}");
        let said = taken(now, Mode::Video, Command::Next, &chord("space"));
        assert_eq!(
            said.is_some_and(|s| s.contains("mpv")),
            !now.lookup(Mode::Video, &chord("space")).is_some()
        );
    }

    #[test]
    fn another_key_for_it_takes_the_first_ones_place() {
        let mut s = open();
        let j = Spot::Chip(Mode::Viewer, Command::Next, chord("j"));
        s.key_press(j);
        assert_eq!(s.at, At::Own(Spot::Other));
        s.key_press(Spot::Other);
        s.key_pressed(chord("ctrl+alt+j")).unwrap().unwrap();
        fresh(&mut s);
        let now = keys(&s, Mode::Viewer, Command::Next);
        assert!(!now.contains(&"j".to_string()) && now.contains(&"ctrl+alt+j".to_string()));
        assert_eq!(s.draft.unsaved(), 2);
        s.key_press(Spot::Chip(Mode::Viewer, Command::Next, chord("l")));
        s.key_press(Spot::Away).unwrap().unwrap();
        fresh(&mut s);
        assert!(!keys(&s, Mode::Viewer, Command::Next).contains(&"l".to_string()));
        assert_eq!(s.at, At::Own(Spot::Plus(Mode::Viewer, Command::Next)));
    }

    /// Compare has the picture's keys behind its own: they are shown there and changed at the picture.
    #[test]
    fn a_lent_key_is_changed_where_it_belongs() {
        let mut s = open();
        s.own.keys.place = Mode::Compare;
        fresh(&mut s);
        let row = s.key_row(Mode::Compare, Command::Quit).unwrap();
        let lent = row.chips.iter().find(|c| c.lent).unwrap().chord;
        let chip = Spot::Chip(Mode::Compare, Command::Quit, lent);
        assert!(s.key_drop(chip).is_none());
        assert!(s.line_said().1);
        s.key_press(chip);
        assert_eq!(s.at, At::Own(Spot::There));
        s.key_press(Spot::There);
        fresh(&mut s);
        assert_eq!(s.at, At::Own(Spot::Chip(Mode::Viewer, Command::Quit, lent)));
    }

    #[test]
    fn the_search_goes_over_all_places_and_finds_a_key_too() {
        let mut s = open();
        s.search = "next picture".into();
        fresh(&mut s);
        let heads: Vec<&str> = s.own.keys.groups.iter().map(|(h, _)| &**h).collect();
        assert_eq!(heads[0], "Picture: Navigate");
        assert!(heads.contains(&"Grid: Navigate"), "{heads:?}");
        assert!(!heads.iter().any(|h| h.starts_with("Compare")), "{heads:?}");
        s.search = "shift+g".into();
        fresh(&mut s);
        assert!(s.key_row(Mode::Viewer, Command::Last).is_some());
        assert!(s.key_row(Mode::Viewer, Command::Next).is_none());
        s.at = At::Own(Spot::Plus(Mode::Grid, Command::Last));
        assert!(s.own_escape().is_none());
        fresh(&mut s);
        assert_eq!((s.own.keys.place, s.search.as_str()), (Mode::Grid, ""));
        assert_eq!(s.at, At::Own(Spot::Plus(Mode::Grid, Command::Last)));
    }
}
