//! The user's programs (`[open_with]`) in their order: the first one has a key of its own. One more is picked from what the
//! system has for pictures, or written by hand.

use super::*;
use crate::list_box;
use blik_core::config::programs::Program;
use blik_core::open_with::{desktop_apps, EditCopy, Entry};
use std::sync::mpsc;

/// What a program gets, in the order of its three words.
const GETS: [(EditCopy, &str, &str); 3] = [
    (EditCopy::Off, words::ORIGINAL, "opens the original file"),
    (EditCopy::Same, words::COPY, "opens a copy"),
    (EditCopy::Png, words::PNG_COPY, "opens a PNG copy"),
];

/// Its words are the ones of the settings with a command: a blank between them, quotes around one that has a blank.
const WORDS: Control = Control::Command("");

#[derive(Default)]
pub(super) struct Programs {
    /// The one that is open.
    open: Option<usize>,
    /// One more that is not whole yet: it stands behind the others, and the file does not know it.
    fresh: Option<Program>,
    /// The system's programs for pictures, and the thread that looks for them.
    found: Vec<Entry>,
    looks: Option<mpsc::Receiver<Vec<Entry>>>,
}

impl Programs {
    /// Looks for the system's programs, beside the window: a hundred files are read for them.
    pub(super) fn look(&mut self, ctx: &egui::Context) {
        if cfg!(windows) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            blik_core::besteffort::send(&tx, desktop_apps());
            ctx.request_repaint();
        });
        self.looks = Some(rx);
    }

    /// Closes the open one; which it was. One that is not whole goes.
    pub(super) fn shut(&mut self) -> Option<usize> {
        self.fresh = None;
        self.open.take()
    }
}

fn command_of(argv: &[String]) -> String {
    let words = argv.iter().cloned().map(Value::from).collect();
    WORDS.text(Some(&Value::Array(words)))
}

fn argv_of(text: &str) -> Result<Vec<String>, String> {
    let words = WORDS.typed(text)?;
    let words = words.as_array().into_iter().flatten();
    Ok(words
        .filter_map(|w| Some(w.as_str()?.to_string()))
        .collect())
}

impl Settings {
    /// Those of the file as it will be, and the one that is not whole yet.
    fn programs(&self) -> Vec<Program> {
        let mut all = self.draft.programs();
        all.extend(self.own.programs.fresh.clone());
        all
    }

    fn open_program(&self) -> Option<Program> {
        self.programs().into_iter().nth(self.own.programs.open?)
    }

    /// The system's programs that are not among the user's.
    fn to_add(&self) -> Vec<&Entry> {
        let mine = self.draft.programs();
        let new = |e: &&Entry| !mine.iter().any(|p| p.name == e.name);
        self.own.programs.found.iter().filter(new).collect()
    }

    pub(super) fn program_lines(&self) -> Vec<Vec<Spot>> {
        let mut out = Vec::new();
        for n in 0..self.programs().len() {
            out.push(vec![Spot::Program(n)]);
            if self.own.programs.open == Some(n) {
                out.extend([
                    vec![Spot::Name],
                    vec![Spot::Starts],
                    vec![Spot::Gets],
                    vec![Spot::Up, Spot::Down, Spot::Out],
                ]);
            }
        }
        if self.own.programs.fresh.is_none() {
            out.push(vec![Spot::More]);
        }
        out
    }

    pub(super) fn program_text(&self, spot: Spot) -> String {
        self.open_program().map_or(String::new(), |p| match spot {
            Spot::Name => p.name,
            _ => command_of(&p.argv),
        })
    }

    pub(super) fn program_name(&self, spot: Spot) -> String {
        let at = match spot {
            Spot::Program(n) => Some(n),
            _ => self.own.programs.open,
        };
        let one = at.and_then(|n| self.programs().into_iter().nth(n));
        one.map_or(String::new(), |p| p.name)
    }

    pub(super) fn program_says(&self, n: usize) -> String {
        let one = self.programs().into_iter().nth(n);
        one.map_or(String::new(), |p| {
            format!("{}: {}, {}", p.name, command_of(&p.argv), gets(p.copy))
        })
    }

    pub(super) fn program_changed(&self, n: usize) -> bool {
        let one = self.programs().into_iter().nth(n);
        one.is_some_and(|p| {
            let saved = self.draft.programs_saved();
            saved.get(n) != Some(&p)
        })
    }

    pub(super) fn gets_says(&self) -> String {
        self.open_program()
            .map_or(String::new(), |p| gets(p.copy).to_string())
    }

    /// The list with one program in another form.
    fn program_put(&mut self, n: usize, new: Program) -> Result<Option<Step>, String> {
        let mut all = self.programs();
        let last = all.len().saturating_sub(1);
        if let Some(p) = all.get_mut(n) {
            *p = new.clone();
        }
        if n == last && self.own.programs.fresh.is_some() {
            if new.name.trim().is_empty() || new.argv.is_empty() {
                self.own.programs.fresh = Some(new);
                return Ok(None);
            }
            let step = self.draft.set_programs(all)?;
            self.own.programs.fresh = None;
            return Ok(Some(step));
        }
        // the one that is not whole stays out of the file
        all.truncate(self.draft.programs().len());
        self.draft.set_programs(all).map(Some)
    }

    pub(super) fn program_typed(&mut self, spot: Spot, text: &str) -> Result<Option<Step>, String> {
        let Some((n, mut p)) = self.own.programs.open.zip(self.open_program()) else {
            return Ok(None);
        };
        match spot {
            Spot::Name => p.name = text.trim().to_string(),
            _ => p.argv = argv_of(text)?,
        }
        self.program_put(n, p)
    }

    pub(super) fn gets_by(&mut self, by: i32) -> Option<Result<Step, String>> {
        let p = self.open_program()?;
        let at = GETS.iter().position(|(c, ..)| *c == p.copy)?;
        let to = usize::try_from(at as i32 + by).ok()?;
        self.gets_to(to)
    }

    pub(super) fn gets_to(&mut self, to: usize) -> Option<Result<Step, String>> {
        let (n, mut p) = self.own.programs.open.zip(self.open_program())?;
        p.copy = GETS.get(to)?.0;
        self.program_put(n, p).transpose()
    }

    pub(super) fn program_press(&mut self, spot: Spot) -> Option<Result<Step, String>> {
        match spot {
            Spot::Program(n) => {
                let was = self.own.programs.shut();
                self.own.programs.open = (was != Some(n)).then_some(n);
            }
            Spot::Up | Spot::Down => {
                let n = self.own.programs.open?;
                let mut all = self.draft.programs();
                let to = if spot == Spot::Up {
                    n.checked_sub(1)?
                } else {
                    n + 1
                };
                if to >= all.len() || n >= all.len() {
                    return None;
                }
                all.swap(n, to);
                let step = self.draft.set_programs(all);
                if step.is_ok() {
                    self.own.programs.open = Some(to);
                }
                return Some(step);
            }
            Spot::Out => return self.program_out(self.own.programs.open?),
            _ => {
                self.own.programs.shut();
                if self.to_add().is_empty() && self.own.programs.looks.is_none() {
                    return self.program_add(0);
                }
                self.list = Some(0);
            }
        }
        None
    }

    pub(super) fn program_out(&mut self, n: usize) -> Option<Result<Step, String>> {
        let mut all = self.draft.programs();
        self.own.programs.shut();
        self.at = At::Own(Spot::Program(n));
        if n >= all.len() {
            return None;
        }
        all.remove(n);
        Some(self.draft.set_programs(all))
    }

    /// The program of line `n` of the list; the last line is one that is written by hand.
    pub(super) fn program_add(&mut self, n: usize) -> Option<Result<Step, String>> {
        self.list = None;
        let mut all = self.draft.programs();
        let picked = self.to_add().get(n).map(|e| Program {
            was: None,
            name: e.name.clone(),
            argv: e.argv.clone(),
            copy: e.copy,
        });
        self.own.programs.open = Some(all.len());
        self.follow = true;
        let Some(new) = picked else {
            self.own.programs.fresh = Some(Program {
                was: None,
                name: String::new(),
                argv: Vec::new(),
                copy: EditCopy::Off,
            });
            self.own_type(Spot::Name, true);
            return None;
        };
        self.at = At::Own(Spot::Program(all.len()));
        all.push(new);
        let step = self.draft.set_programs(all);
        if step.is_err() {
            self.own.programs.open = None;
        }
        Some(step)
    }

    /// A key while the list of programs is open.
    pub(in crate::settings) fn add_key(&mut self, n: usize, chord: &KeyChord) -> Option<Act> {
        let last = self.to_add().len();
        self.list = Some(match chord.key {
            Key::Down => (n + 1).min(last),
            Key::Up => n.saturating_sub(1),
            Key::Home | Key::PageUp => 0,
            Key::End | Key::PageDown => last,
            Key::Enter | Key::Space => return Some(Act::Own(Do::Add(n))),
            Key::Esc | Key::Tab => return Some(Act::Own(Do::List)),
            Key::Char(c) if chord.mods == Mods::NONE => {
                let all = self.to_add();
                let begins = |i: &usize| {
                    let name = all.get(*i).map(|e| e.name.to_lowercase());
                    name.is_some_and(|w| w.starts_with(c))
                };
                (n + 1..=last).chain(0..=n).find(begins).unwrap_or(n)
            }
            _ => n,
        });
        self.follow = true;
        None
    }

    /// What is missing of the program that is written by hand, when the window shall be saved. Nothing at all typed: it goes.
    pub(in crate::settings) fn half_made(&mut self) -> bool {
        let Some(new) = &self.own.programs.fresh else {
            return false;
        };
        if new.name.is_empty() && new.argv.is_empty() {
            self.own.programs.shut();
            return false;
        }
        let (spot, words) = if new.name.is_empty() {
            (Spot::Name, "The new program needs a name")
        } else {
            (Spot::Starts, "The new program needs a command")
        };
        (self.at, self.follow) = (At::Own(spot), true);
        self.say(words, true);
        true
    }

    /// `Enter` in the name of a new one: what it starts comes next.
    pub(in crate::settings) fn next_field(&self) -> Option<Act> {
        let fresh = self.own.programs.fresh.is_some() && self.at == At::Own(Spot::Name);
        fresh.then_some(Act::Own(Do::Press(Spot::Starts)))
    }

    pub(super) fn paint_programs(&mut self, ui: &mut egui::Ui, d: &mut Drawing) {
        if let Some(rx) = &self.own.programs.looks {
            match rx.try_recv() {
                Ok(found) => (self.own.programs.found, self.own.programs.looks) = (found, None),
                Err(mpsc::TryRecvError::Disconnected) => self.own.programs.looks = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        let first = self.key_of(Command::OpenWith(1));
        let menu = self.key_of(Command::OpenWithMenu);
        let mut says_it = String::new();
        if let Some(k) = &first {
            says_it.push_str(&format!("{k} starts the first one. "));
        }
        match &menu {
            Some(k) => says_it.push_str(&format!("{k} lists all of them")),
            None => says_it.push_str("The menu \"Open with\" lists all of them"),
        }
        says_it.push_str(", followed by the other installed programs that open pictures.");
        sentence(ui, d, &says_it);
        ui.add_space(4.0);
        for (n, p) in self.programs().iter().enumerate() {
            self.paint_program(ui, d, n, p, first.as_deref().filter(|_| n == 0));
        }
        if self.own.programs.fresh.is_some() {
            return;
        }
        ui.add_space(8.0);
        let words = words::ADD_PROGRAM;
        let across = across(ui);
        let (_, line) = ui.allocate_space(vec2(across.span(), FIELD_H));
        let w = wide(ui, words, style::BODY) + 24.0;
        let at = Rect::from_min_size(pos2(across.min + 17.0, line.top()), vec2(w, FIELD_H));
        self.own_button(ui, d, at, Spot::More, words, Face::Plain);
        if self.at == At::Own(Spot::More) {
            d.list_at = Some(at);
            if self.follow {
                let none = egui::style::ScrollAnimation::none();
                ui.scroll_to_rect_animation(at.expand(12.0), None, none);
            }
        }
    }

    fn paint_program(
        &mut self,
        ui: &mut egui::Ui,
        d: &mut Drawing,
        n: usize,
        p: &Program,
        key: Option<&str>,
    ) {
        const LABEL: f32 = 96.0;
        let open = self.own.programs.open == Some(n);
        let here = self.at == At::Own(Spot::Program(n))
            || open
                && matches!(
                    self.at,
                    At::Own(
                        Spot::Name | Spot::Starts | Spot::Gets | Spot::Up | Spot::Down | Spot::Out
                    )
                );
        let inner = across(ui).span() - 21.0 - 12.0 - 24.0;
        let hint = "{path} is the picture. Separate arguments with spaces.";
        let words: Vec<&str> = GETS.iter().map(|(_, w, _)| *w).collect();
        let widths: Vec<f32> = words
            .iter()
            .map(|w| wide(ui, w, style::BODY) + 24.0)
            .collect();
        let gets_h = FIELD_H * flow(&widths, 0.0, inner - LABEL).1.len() as f32;
        let inside = 3.0 * (FIELD_H + GAP) + 18.0 + gets_h;
        let high = 44.0 + if open { inside + 24.0 } else { 0.0 };
        let changed = self.own_marks(Spot::Program(n)).1;
        let Some(r) = self.own_row(ui, d, (Spot::Program(n), here, changed), high) else {
            return;
        };
        let left = r.left() + 21.0;
        let mut right = r.right() - GAP;
        if let Some(key) = key {
            let end = pos2(right, r.top() + 22.0);
            let font = style::prop(style::SUB);
            let at = ui
                .painter()
                .text(end, egui::Align2::RIGHT_CENTER, key, font, d.dim);
            right = at.left() - GAP;
        }
        // a click on the words opens it, as a click on a button does
        let id = Id::unique("settings program").with(n);
        let top = Rect::from_min_max(r.min, pos2(r.right(), r.top() + 44.0));
        let resp = ui.interact(top, id, Sense::click());
        says(&resp, egui::Role::Button, self.program_says(n), Some(open));
        if resp.clicked() {
            d.acts.push(Act::Own(Do::Press(Spot::Program(n))));
        }
        d.outline(
            ui,
            top.shrink2(vec2(2.0, 2.0)),
            self.at == At::Own(Spot::Program(n)),
        );
        d.place(ui, Spot::Program(n).name(), top);
        let name = if p.name.is_empty() {
            words::NEW_PROGRAM
        } else {
            &p.name
        };
        let line =
            |y: f32| Rect::from_x_y_ranges(left..=right, r.top() + y - 9.0..=r.top() + y + 9.0);
        // the user's words, however long they are: what has no room is cut with three dots
        d.put_any(ui, line(14.0), name, style::prop(style::BODY), d.text);
        let gets = gets(p.copy);
        let gets_w = wide(ui, gets, style::SUB) + 10.0;
        let command = line(31.0);
        let command = command.with_max_x((command.right() - gets_w).max(left));
        let font = style::mono(style::SUB);
        let end = d.put_any(ui, command, &command_of(&p.argv), font, d.faint);
        let after = line(31.0).with_min_x(if p.argv.is_empty() { left } else { end + 10.0 });
        d.put_any(ui, after, gets, style::prop(style::SUB), d.faint);
        if !open {
            return;
        }
        let at = under(ui, r, r.top() + 44.0, d.accent);
        let x = at.left() + LABEL;
        let mut y = at.top();
        let label = |d: &mut Drawing, y: f32, words: &str| {
            let at = Rect::from_min_size(pos2(at.left(), y), vec2(LABEL - GAP, FIELD_H));
            d.put(ui, at, words, style::prop(style::BODY), d.dim);
        };
        label(d, y, words::NAME);
        let whole = at.width() - LABEL;
        let field = Rect::from_min_size(pos2(x, y), vec2(whole.min(200.0), FIELD_H));
        let y_starts = y + FIELD_H + GAP;
        label(d, y_starts, words::COMMAND);
        let y_hint = y_starts + FIELD_H + 1.0;
        y = y_hint + 17.0 + GAP;
        label(d, y, words::OPENS);
        let hint_at = Rect::from_min_size(pos2(x, y_hint), vec2(whole, 17.0));
        d.put(ui, hint_at, hint, style::prop(style::SUB), d.faint);
        let chosen = GETS.iter().position(|(c, ..)| *c == p.copy).unwrap_or(0);
        self.own_parts(
            ui,
            d,
            pos2(x, y),
            whole,
            Spot::Gets,
            &words,
            chosen,
            Do::Gets,
        );
        y += gets_h + GAP;
        let mut left = x;
        for (spot, words, face) in [
            (Spot::Up, words::MOVE_UP, Face::Plain),
            (Spot::Down, words::MOVE_DOWN, Face::Plain),
            (Spot::Out, words::REMOVE, Face::Away),
        ] {
            let w = wide(ui, words, style::BODY) + 24.0;
            let at = Rect::from_min_size(pos2(left, y), vec2(w, FIELD_H));
            self.own_button(ui, d, at, spot, words, face);
            left += w + GAP;
        }
        self.own_field(ui, d, field, Spot::Name, words::NAME.into(), "", false);
        let field = Rect::from_min_size(pos2(x, y_starts), vec2(whole, FIELD_H));
        let name = words::COMMAND.to_string();
        self.own_field(ui, d, field, Spot::Starts, name, "", true);
    }

    /// The programs to add, over everything else.
    pub(in crate::settings) fn paint_add(&mut self, ctx: &egui::Context, d: &mut Drawing) {
        let (Some(on), Some(from)) = (self.list, d.list_at) else {
            return;
        };
        let found = self.to_add().into_iter().map(|e| list_box::Line {
            name: e.name.clone(),
            words: command_of(&e.argv),
            ..Default::default()
        });
        let hand = list_box::Line {
            name: words::OTHER_PROGRAM.to_string(),
            ..Default::default()
        };
        let lines: Vec<_> = found.chain([hand]).collect();
        let from = Rect::from_min_size(from.min, vec2(420.0, from.height()));
        let (clicked, beside) = d.list(ctx, "programs", from, &lines, on);
        if let Some(n) = clicked {
            d.acts.push(Act::Own(Do::Add(n)));
        } else if beside {
            d.acts.push(Act::Own(Do::List));
        }
    }
}

fn gets(copy: EditCopy) -> &'static str {
    let one = GETS.iter().find(|(c, ..)| *c == copy);
    one.map_or("", |(_, _, says)| says)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> Settings {
        let draft = Draft::open(None).unwrap();
        let before = draft.config();
        let mut s = Settings::new(draft, before, page_of("open_with").unwrap());
        s.own.door = Some(Door::OpenWith);
        s.own.row = "open_with";
        s.own.programs.found = ["Gwenview", "Krita"]
            .map(|name| Entry {
                name: name.into(),
                argv: vec![name.to_lowercase(), "{path}".into()],
                copy: EditCopy::Off,
            })
            .into();
        s
    }

    fn names(s: &Settings) -> Vec<String> {
        s.programs().into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn a_program_of_the_system_is_added_once() {
        let mut s = open();
        s.at = At::Own(Spot::More);
        s.program_press(Spot::More);
        assert_eq!((s.list, s.to_add().len()), (Some(0), 2));
        s.program_add(1).unwrap().unwrap();
        assert_eq!(
            (names(&s), s.at),
            (vec!["Krita".to_string()], At::Own(Spot::Program(0)))
        );
        let left: Vec<_> = s.to_add().iter().map(|e| e.name.clone()).collect();
        assert_eq!(left, ["Gwenview"]);
        assert_eq!(
            s.program_says(0),
            "Krita: krita {path}, opens the original file"
        );
        s.gets_by(1).unwrap().unwrap();
        assert_eq!(s.gets_says(), "opens a copy");
        assert!(s.gets_to(2).unwrap().is_ok() && s.gets_by(1).is_none());
        s.program_add(0).unwrap().unwrap();
        assert_eq!(names(&s), ["Krita", "Gwenview"]);
        // the open one moves with its place
        s.program_press(Spot::Up).unwrap().unwrap();
        assert_eq!(
            (names(&s)[0].as_str(), s.own.programs.open),
            ("Gwenview", Some(0))
        );
        assert!(s.program_press(Spot::Up).is_none());
        s.program_press(Spot::Out).unwrap().unwrap();
        assert_eq!(
            (names(&s), s.own.programs.open),
            (vec!["Krita".to_string()], None)
        );
    }

    /// One that is written by hand is nobody's until it has a name and something to start.
    #[test]
    fn a_program_by_hand_waits_until_it_is_whole() {
        let mut s = open();
        assert!(s.program_add(2).is_none());
        assert_eq!((s.at, s.draft.unsaved()), (At::Own(Spot::Name), 0));
        assert_eq!(s.next_field(), Some(Act::Own(Do::Press(Spot::Starts))));
        assert!(!s.half_made(), "nothing typed is nothing missing");
        s.program_add(2);
        assert!(s.program_typed(Spot::Name, " My tool ").unwrap().is_none());
        assert!(s.half_made() && s.at == At::Own(Spot::Starts));
        assert!(s.gets_to(1).is_none());
        assert!(s.program_typed(Spot::Starts, "\"open").is_err());
        let step = s.program_typed(Spot::Starts, "\"my tool\" -x").unwrap();
        let made = &step.unwrap().config.open_with[0];
        assert_eq!(made.argv, ["my tool", "-x", "{path}"]);
        assert_eq!((made.name.as_str(), made.copy), ("My tool", EditCopy::Same));
        assert!(s.own.programs.fresh.is_none() && !s.half_made());
        assert_eq!(s.program_text(Spot::Starts), "\"my tool\" -x {path}");
        assert!(s.program_changed(0));
        // Esc on one that is not whole: it was never there
        s.program_add(2);
        assert_eq!(names(&s).len(), 2);
        s.own.programs.shut();
        assert_eq!(names(&s).len(), 1);
    }
}
