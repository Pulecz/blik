//! What a person has made of their own and the settings window changes in place (T-632, D-524): single colours, the folders of
//! the keys 1 to 9, the keys, the programs. A change is kept as what is wanted, not as a text, so that it can be made again in a
//! file another program wrote meanwhile.

use super::super::edit::{blocks, change, change_in, uncommented};
use super::super::pages::Door;
use super::super::programs::{self, Program};
use super::super::read::{apply_keys, expand_tilde, targets_from_toml};
use super::super::theme::{parse_hex_color, read_theme, Palette, COLOR_KEYS};
use super::super::write::forget_targets;
use super::{Draft, Folders, Step, Text};
use crate::input::{Command, KeyChord, Keymap, Mode};
use crate::open_with::PATH;
use crate::DEFAULT_CONFIG;
use std::path::{Path, PathBuf};
use toml::Value;

/// One change behind a door.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Own {
    /// `None`: the theme's.
    Color(&'static str, Option<[u8; 3]>),
    /// A key from 1 to 9 and its folder as it was typed.
    Folder(u8, Option<String>),
    Key(Mode, KeyChord, KeyTo),
    /// All of them in their order, and the names that were in the file.
    Programs(Vec<String>, Vec<Program>),
}

/// What a key shall do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyTo {
    /// What it does without a line in the file.
    First,
    Does(Command),
    Nothing,
}

/// The folder of one of the keys 1 to 9.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Folder {
    /// As the file or the user writes it; empty: there is none.
    pub text: String,
    pub dir: Option<PathBuf>,
    /// The folder tree set it, not the file.
    pub by_tree: bool,
}

impl Own {
    pub(super) fn door(&self) -> Door {
        match self {
            Own::Color(..) => Door::Colors,
            Own::Folder(..) => Door::Targets,
            Own::Key(..) => Door::Keys,
            Own::Programs(..) => Door::OpenWith,
        }
    }

    /// Whether it is about the same thing as `other`: the later one counts.
    fn replaces(&self, other: &Own) -> bool {
        match (self, other) {
            (Own::Color(a, _), Own::Color(b, _)) => a == b,
            (Own::Folder(a, _), Own::Folder(b, _)) => a == b,
            (Own::Key(m, a, _), Own::Key(n, b, _)) => (m, a) == (n, b),
            (Own::Programs(..), Own::Programs(..)) => true,
            _ => false,
        }
    }

    pub(super) fn put(&self, text: &str) -> Result<String, String> {
        match self {
            Own::Color(key, to) => {
                let value = to.map(|[r, g, b]| Value::from(format!("#{r:02x}{g:02x}{b:02x}")));
                change(text, "colors", key, value.as_ref())
                    .map_err(|e| format!("[colors] {key}: {e}"))
            }
            Own::Folder(n, to) => {
                let value = to.as_deref().map(Value::from);
                change(text, "targets", &n.to_string(), value.as_ref())
                    .map_err(|e| format!("[targets] {n}: {e}"))
            }
            Own::Key(mode, chord, to) => key_to(text, *mode, chord, *to)
                .map_err(|e| format!("[keys.{}] {}: {e}", mode.name(), chord.config_name())),
            Own::Programs(known, wanted) => {
                programs::with(text, known, wanted).map_err(|e| format!("[open_with]: {e}"))
            }
        }
    }
}

/// The folders `table` names.
pub(super) fn folders_in(table: &toml::Table) -> Folders {
    targets_from_toml(table, "", &mut Vec::new())
}

fn keymap_of(table: &toml::Table) -> Keymap {
    let mut keys = Keymap::defaults();
    apply_keys(&mut keys, table, "");
    keys
}

/// `text` with `chord` doing `to` in `mode`. A key can have several lines, one for each way to write it (`esc` and `escape`):
/// the last one counts, so one is left at most.
fn key_to(text: &str, mode: Mode, chord: &KeyChord, to: KeyTo) -> Result<String, String> {
    let path = ["keys", mode.name()];
    let table: toml::Table = toml::from_str(text).map_err(|e| e.message().to_string())?;
    let keys = table.get("keys").and_then(|k| k.get(mode.name()));
    let is = |k: &&String| k.parse::<KeyChord>().is_ok_and(|c| c == *chord);
    let mut lines: Vec<&String> = keys
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(|t| t.keys())
        .filter(is)
        .collect();
    let word = match to {
        KeyTo::First => None,
        KeyTo::Does(cmd) => Some(Value::from(cmd.name())),
        KeyTo::Nothing => Some("none".into()),
    };
    let stays = word.is_some().then(|| lines.pop()).flatten();
    let mut new = text.to_string();
    for line in &lines {
        new = change_in(&new, &path, line, None)?;
    }
    match word {
        None => Ok(new),
        Some(word) => {
            let name = stays.map_or_else(|| written(mode, chord), Clone::clone);
            change_in(&new, &path, &name, Some(&word))
        }
    }
}

/// How the template writes `chord` in the table of `mode`, so that a line goes under its own comment; else as the status line
/// shows it.
fn written(mode: Mode, chord: &KeyChord) -> String {
    let name = format!("keys.{}", mode.name());
    let all = blocks(DEFAULT_CONFIG);
    let lines = all.iter().find(|b| b.name == name).map(|b| b.lines.clone());
    let lines = lines.and_then(|at| DEFAULT_CONFIG.get(at));
    let key = |l: &str| {
        let line = toml::from_str::<toml::Table>(uncommented(l)?).ok()?;
        let (key, _) = line.into_iter().next()?;
        (key.parse::<KeyChord>().ok()? == *chord).then_some(key)
    };
    let twin = lines.into_iter().flat_map(str::lines).find_map(key);
    twin.unwrap_or_else(|| chord.config_name())
}

/// `dir` as a person writes it: `~` for the home folder.
pub fn as_written(dir: &Path) -> String {
    let below = crate::os::home().and_then(|h| dir.strip_prefix(h).ok().map(Path::to_path_buf));
    match below {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => dir.display().to_string(),
    }
}

impl Draft {
    /// The changes with `new` in place of older ones about the same thing, without those that change nothing in the file.
    pub(super) fn with_own(&self, new: Vec<Own>) -> Vec<Own> {
        let mut own = self.own.clone();
        // read once: a set of keys can be hundreds of changes
        let keys = new.iter().any(|o| matches!(o, Own::Key(..)));
        let keys = keys.then(|| keymap_of(&self.saved.table));
        for o in new {
            own.retain(|old| !o.replaces(old));
            let same = match &o {
                Own::Color(key, to) => color_in(&self.saved, key) == *to,
                Own::Folder(n, to) => {
                    let to = to.as_deref().map(expand_tilde);
                    self.folders.get(usize::from(*n) - 1) == Some(&to)
                }
                Own::Key(mode, chord, to) => keys.as_ref().is_some_and(|k| {
                    let first = || Keymap::defaults().own(*mode, chord);
                    k.own(*mode, chord)
                        == match to {
                            KeyTo::First => first(),
                            KeyTo::Does(cmd) => Some(*cmd),
                            KeyTo::Nothing => None,
                        }
                }),
                Own::Programs(_, wanted) => *wanted == programs_in(&self.saved),
            };
            if !same {
                own.push(o);
            }
        }
        own
    }

    /// How many changes `own` is for the user: a program is one, and so is another order of those that are left.
    pub(super) fn many(&self, own: &Own) -> usize {
        let Own::Programs(_, wanted) = own else {
            return 1;
        };
        let had = programs_in(&self.saved);
        let out = had
            .iter()
            .filter(|h| !wanted.iter().any(|w| w.was == h.was))
            .count();
        let other = wanted.iter().filter(|w| !had.contains(w)).count();
        let place = |w: &Program| had.iter().position(|h| h.was == w.was);
        let left: Vec<usize> = wanted.iter().filter_map(place).collect();
        out + other + usize::from(!left.is_sorted())
    }

    fn put_own(&mut self, own: Vec<Own>) -> Result<Step, String> {
        self.step(Vec::new(), own)
    }

    pub fn color_changed(&self, key: &str) -> bool {
        let is = |o: &Own| matches!(o, Own::Color(k, _) if *k == key);
        self.own.iter().any(is)
    }

    /// The user's own colour for `key`; `None` where the theme's counts.
    pub fn color(&self, key: &str) -> Option<[u8; 3]> {
        color_in(&self.now, key)
    }

    /// The theme's colours, without the user's own over them.
    pub fn theme_colors(&self) -> Palette {
        read_theme(self.theme(), self.themes().as_deref())
            .map_or_else(|_| Palette::default(), |(p, _)| p)
    }

    /// `None`: the theme's again. A colour that is the theme's stays the user's own when it was picked: another theme keeps it.
    pub fn set_color(&mut self, key: &'static str, to: Option<[u8; 3]>) -> Result<Step, String> {
        self.put_own(vec![Own::Color(key, to)])
    }

    /// The folders as the running window has them, where the tree may have set one that the file does not name.
    pub fn folders_are(&mut self, now: &Folders) {
        self.folders.clone_from(now);
    }

    pub(super) fn folders_now(&self) -> Folders {
        let mut all = self.folders.clone();
        for o in &self.own {
            if let Own::Folder(n, to) = o {
                if let Some(slot) = all.get_mut(usize::from(*n) - 1) {
                    *slot = to.as_deref().map(expand_tilde);
                }
            }
        }
        all
    }

    /// The folder of the key `n`, from 1 to 9.
    pub fn folder(&self, n: u8) -> Folder {
        let said = self.now.table.get("targets");
        let said = said.and_then(|t| t.get(n.to_string())?.as_str());
        let dir = self.folders_now().into_iter().nth(usize::from(n) - 1);
        let dir = dir.flatten();
        let by_tree = dir.is_some() && dir != said.map(expand_tilde);
        Folder {
            text: match (&dir, said) {
                (None, _) => String::new(),
                (Some(_), Some(said)) if !by_tree => said.to_string(),
                (Some(dir), _) => as_written(dir),
            },
            dir,
            by_tree,
        }
    }

    /// `typed` as the folder of the key `n`; nothing typed: none.
    pub fn set_folder(&mut self, n: u8, typed: &str) -> Result<Step, String> {
        self.put_folder(n, typed.trim())
    }

    /// [`Draft::set_folder`] for one that was picked from the disk: every sign of its name counts, a blank at its end too,
    /// and a name the file cannot hold is refused (D-529).
    pub fn pick_folder(&mut self, n: u8, dir: &Path) -> Result<Step, String> {
        match dir.to_str() {
            Some(_) => self.put_folder(n, &as_written(dir)),
            None => Err(format!(
                "{}: the name is not UTF-8, config.toml cannot hold it",
                dir.display()
            )),
        }
    }

    fn put_folder(&mut self, n: u8, typed: &str) -> Result<Step, String> {
        let whole = |t: &str| t == "~" || expand_tilde(t).is_absolute();
        if !typed.is_empty() && !whole(typed) {
            return Err(format!(
                "{typed:?} is not a whole path: it begins with ~ or at the top"
            ));
        }
        let to = (!typed.is_empty()).then(|| typed.to_string());
        self.put_own(vec![Own::Folder(n, to)])
    }

    /// The keys whose folder is changed: once saved, the file with the tree's own does not say them any more.
    pub fn folders_changed(&self) -> Vec<u8> {
        let one = |o: &Own| match o {
            Own::Folder(n, _) => Some(*n),
            _ => None,
        };
        self.own.iter().filter_map(one).collect()
    }

    /// [`Draft::save`], and what the tree had saved for the same keys in `state` goes: it would lie over config.toml.
    pub fn save_over(&mut self, state: Option<&Path>) -> Result<Step, String> {
        let slots = self.folders_changed();
        if let (Some(state), false) = (state, slots.is_empty()) {
            // a file nobody can read now cannot be cleared behind the save either
            forget_targets(state, &[])?;
        }
        let step = self.save()?;
        if let (Some(state), false) = (state, slots.is_empty()) {
            forget_targets(state, &slots)?;
        }
        Ok(step)
    }

    /// Gives keys something to do, or their first meaning back.
    pub fn set_keys(&mut self, all: &[(Mode, KeyChord, KeyTo)]) -> Result<Step, String> {
        let first = Keymap::defaults();
        let mut own = Vec::new();
        for (mode, chord, to) in all {
            if chord.mods.super_ || !chord.key.is_sent() {
                return Err(format!("{} never comes to blik", chord.config_name()));
            }
            let was = first.own(*mode, chord);
            let to = match to {
                KeyTo::Does(cmd) if was == Some(*cmd) => KeyTo::First,
                KeyTo::Nothing if was.is_none() => KeyTo::First,
                to => *to,
            };
            own.push(Own::Key(*mode, *chord, to));
        }
        self.put_own(own)
    }

    /// The keys that are changed, each with what it does in the file as it is.
    pub fn keys_changed(&self) -> Vec<(Mode, KeyChord, Option<Command>)> {
        let keys = self.own.iter().filter_map(|o| match o {
            Own::Key(mode, chord, _) => Some((*mode, *chord)),
            _ => None,
        });
        let keys: Vec<_> = keys.collect();
        let was = (!keys.is_empty()).then(|| keymap_of(&self.saved.table));
        let of = |(m, k): (Mode, KeyChord)| (m, k, was.as_ref().and_then(|w| w.own(m, &k)));
        keys.into_iter().map(of).collect()
    }

    /// The programs as the file has them.
    pub fn programs_saved(&self) -> Vec<Program> {
        programs_in(&self.saved)
    }

    /// The name of the theme the single colours lie over.
    pub fn theme(&self) -> &str {
        let ui = self.now.table.get("ui").and_then(|t| t.get("theme"));
        ui.and_then(Value::as_str).unwrap_or("dark")
    }

    /// The user's programs in their order.
    pub fn programs(&self) -> Vec<Program> {
        let changed = self.own.iter().find_map(|o| match o {
            Own::Programs(_, wanted) => Some(wanted.clone()),
            _ => None,
        });
        changed.unwrap_or_else(|| programs_in(&self.saved))
    }

    pub fn set_programs(&mut self, mut wanted: Vec<Program>) -> Result<Step, String> {
        let had = programs_in(&self.saved);
        for (i, p) in wanted.iter_mut().enumerate() {
            p.name = p.name.trim().to_string();
            if p.name.is_empty() {
                return Err("a program needs a name".into());
            }
            if p.argv.first().is_none_or(|a| a.trim().is_empty()) {
                return Err(format!("{}: what shall start is missing", p.name));
            }
            // blik adds the picture at the end: said in the file, nobody has to know it
            let untouched = had.get(i).is_some_and(|h| h == p) || had.contains(p);
            if untouched {
                continue; // one that blik skips stays in the file, and does not hold up the others
            }
            if !p.argv.iter().any(|a| a.contains(PATH)) {
                p.argv.push(PATH.into());
            }
            if let Some(why) = crate::open_with::text_fault(&p.argv) {
                return Err(format!("{}: {why}", p.name));
            }
        }
        for (i, p) in wanted.iter().enumerate() {
            if wanted.iter().skip(i + 1).any(|q| q.name == p.name) {
                return Err(format!("there is a program called {:?} already", p.name));
            }
        }
        let known = had.into_iter().filter_map(|p| p.was).collect();
        self.put_own(vec![Own::Programs(known, wanted)])
    }

    /// Everything behind `door` as it was at first.
    pub fn as_first(&mut self, door: Door) -> Result<Step, String> {
        match door {
            Door::Colors => self.put_own(COLOR_KEYS.map(|k| Own::Color(k, None)).into()),
            Door::Targets => self.put_own((1..=9).map(|n| Own::Folder(n, None)).collect()),
            Door::OpenWith => self.set_programs(Vec::new()),
            Door::Keys => {
                let mut all = Vec::new();
                for mode in Mode::ALL {
                    let keys = self.now.table.get("keys").and_then(|k| k.get(mode.name()));
                    let lines = keys.and_then(Value::as_table).into_iter();
                    let chords = lines.flat_map(|t| t.keys()).filter_map(|k| k.parse().ok());
                    all.extend(chords.map(|c| Own::Key(mode, c, KeyTo::First)));
                }
                self.put_own(all)
            }
            Door::Icon => self.put_own(Vec::new()),
        }
    }
}

fn color_in(text: &Text, key: &str) -> Option<[u8; 3]> {
    parse_hex_color(text.table.get("colors")?.get(key)?.as_str()?)
}

fn programs_in(text: &Text) -> Vec<Program> {
    let all = programs::entries(&text.table).into_iter();
    let to = |e: crate::open_with::Entry| Program {
        was: Some(e.name.clone()),
        name: e.name,
        argv: e.argv,
        copy: e.copy,
    };
    all.map(to).collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{keys as rows, of};
    use super::*;
    use crate::config::tests::scratch;
    use crate::open_with::EditCopy;

    fn chord(k: &str) -> KeyChord {
        k.parse().unwrap()
    }

    #[test]
    fn a_colour_goes_over_the_theme_and_off_it_again() {
        let mut d = of(DEFAULT_CONFIG);
        let step = d.set_color("accent", Some([0xe0, 0x8a, 0x5a])).unwrap();
        assert_eq!(rows(&step), ["colors"]);
        assert_eq!(step.config.palette.accent, [0xe0, 0x8a, 0x5a]);
        let twin = "# accent = \"#54a0f0\"\naccent = \"#e08a5a\"\n";
        assert!(d.now.text.contains(twin));
        assert_eq!((d.unsaved(), d.count(Door::Colors)), (1, Some(1)));
        assert_eq!(d.theme_colors(), Palette::default());
        d.set_color("text", Some([1, 2, 3])).unwrap();
        assert_eq!(d.unsaved(), 2);
        let step = d.set_color("accent", None).unwrap();
        assert_eq!(step.config.palette.accent, Palette::default().accent);
        let step = d.as_first(Door::Colors).unwrap();
        assert_eq!(step.config.palette, Palette::default());
        assert_eq!((d.unsaved(), d.now.text.as_str()), (0, DEFAULT_CONFIG));
        // over a light theme the theme's colour is that theme's
        let mut d = of("[ui]\ntheme = \"black\"\n[colors]\naccent = \"#ffffff\"\nodd = 1\n");
        let black = read_theme("black", None).unwrap().0;
        assert_eq!(d.theme_colors(), black);
        let step = d.set_color("accent", None).unwrap();
        assert_eq!(step.config.palette.accent, black.accent);
        assert_eq!(rows(&d.take_back()), ["colors"]);
        assert_eq!(d.color("accent"), Some([255; 3]));
    }

    #[test]
    fn a_folder_counts_from_now_on_and_no_longer_what_the_tree_said() {
        let dir = scratch("own-folders");
        let (file, state) = (dir.join("config.toml"), dir.join("targets.toml"));
        std::fs::write(&file, "[targets]\n1 = \"~/keep\"\n2 = \"/two\"\n").unwrap();
        std::fs::write(&state, "[targets]\n2 = \"/tree/2\"\n3 = \"/tree/3\"\n").unwrap();
        let mut d = Draft::open(Some(&file)).unwrap();
        let mut run = folders_in(&d.saved.table);
        (run[1], run[2]) = (Some("/tree/2".into()), Some("/tree/3".into()));
        d.folders_are(&run);
        let said = |d: &Draft, n| (d.folder(n).text, d.folder(n).by_tree);
        assert_eq!(said(&d, 1), ("~/keep".to_string(), false));
        assert_eq!(said(&d, 2), ("/tree/2".to_string(), true));
        assert_eq!(said(&d, 9), (String::new(), false));
        assert_eq!(d.count(Door::Targets), Some(3));
        let step = d.set_folder(2, " /mine ").unwrap();
        assert_eq!((rows(&step), d.unsaved()), (vec!["targets"], 1));
        assert_eq!(step.config.targets[1], Some("/mine".into()));
        assert_eq!(said(&d, 2), ("/mine".to_string(), false));
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let mut d = Draft::open(Some(&file)).unwrap();
            let step = d.pick_folder(4, Path::new("/mine ")).unwrap();
            assert_eq!(step.config.targets[3], Some("/mine ".into()), "as it is");
            let odd = Path::new(std::ffi::OsStr::from_bytes(b"/m\xff"));
            let e = d.pick_folder(4, odd).err().unwrap();
            assert!(e.contains("not UTF-8"), "{e}");
            assert_eq!(d.folders_now()[3], Some("/mine ".into()));
        }
        assert!(d
            .set_folder(4, "mine")
            .err()
            .unwrap()
            .contains("whole path"));
        // the third is only the tree's: taken out it is gone, and the file never named it
        d.set_folder(3, "").unwrap();
        assert_eq!(d.unsaved(), 2);
        // as it was: no change
        d.set_folder(1, "/x").unwrap();
        d.set_folder(1, "~/keep").unwrap();
        assert_eq!((d.unsaved(), d.folders_changed()), (2, vec![2, 3]));
        d.save_over(Some(&state)).unwrap();
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "[targets]\n1 = \"~/keep\"\n2 = \"/mine\"\n"
        );
        assert!(!std::fs::read_to_string(&state).unwrap().contains("/tree"));
        assert_eq!((said(&d, 2).1, said(&d, 3).0), (false, String::new()));
        // the file changes in an editor: what the tree set stays, the rest is the file's
        run = d.folders_now();
        run[4] = Some("/tree/5".into());
        d.folders_are(&run);
        std::fs::write(&file, "[targets]\n1 = \"/one\"\n5 = \"/five\"\n").unwrap();
        let d = d.again().unwrap();
        assert_eq!(said(&d, 1), ("/one".to_string(), false));
        assert_eq!(said(&d, 5), ("/tree/5".to_string(), true));
        assert_eq!(said(&d, 2), (String::new(), false));
        // nothing is written while the tree's own file is broken
        let mut d = d;
        std::fs::write(&state, "[targets\n").unwrap();
        d.set_folder(6, "/six").unwrap();
        assert!(d.save_over(Some(&state)).is_err());
        assert!(!std::fs::read_to_string(&file).unwrap().contains("six"));
        assert_eq!(d.unsaved(), 1);
    }

    /// T-632: every key blik has, to something else, to nothing and back, from the template and into it again.
    #[test]
    fn every_key_goes_into_the_file_and_out_of_it() {
        let first = Keymap::defaults();
        for mode in Mode::ALL {
            let mut d = of(DEFAULT_CONFIG);
            let mut all: Vec<KeyChord> = first
                .bindings(mode)
                .iter()
                .map(|(k, _)| chord(k))
                .filter(|c| first.own(mode, c).is_some())
                .collect();
            // two that no table has
            all.extend([chord("ctrl+alt+7"), chord("shift+f12")]);
            for c in all {
                let at = format!("{} {}", mode.name(), c.config_name());
                let was = first.own(mode, &c);
                let other = match was {
                    Some(Command::Help) => Command::Quit,
                    _ => Command::Help,
                };
                let step = d.set_keys(&[(mode, c, KeyTo::Does(other))]);
                let step = step.unwrap_or_else(|e| panic!("{at}: {e}"));
                assert_eq!(step.config.keymap.own(mode, &c), Some(other), "{at}");
                assert_eq!((rows(&step), d.unsaved()), (vec!["keys"], 1), "{at}");
                let new = d.now.text.lines().count() - DEFAULT_CONFIG.lines().count();
                assert_eq!(new, 1, "{at}: under its comment, no table of its own");
                let step = d.set_keys(&[(mode, c, KeyTo::Nothing)]).unwrap();
                assert_eq!(step.config.keymap.own(mode, &c), None, "{at}");
                assert_eq!(d.unsaved(), usize::from(was.is_some()), "{at}");
                let step = d.set_keys(&[(mode, c, KeyTo::First)]).unwrap();
                assert_eq!(step.config.keymap, first, "{at}");
                assert!(d.now.text == DEFAULT_CONFIG, "{at}");
            }
        }
    }

    #[test]
    fn of_two_ways_to_write_a_key_one_line_is_left() {
        let two = "[keys.viewer]\nesc = \"next\" # mine\nescape = \"prev\"\nj = \"next\"\n";
        let mut d = of(two);
        let esc = chord("esc");
        assert_eq!(
            d.config().keymap.own(Mode::Viewer, &esc),
            Some(Command::Prev)
        );
        let does = |cmd| [(Mode::Viewer, esc, KeyTo::Does(cmd))];
        d.set_keys(&does(Command::Help)).unwrap();
        assert!(d.config().warnings.is_empty(), "{}", d.now.text);
        assert_eq!(d.now.text.matches("esc").count(), 1, "{}", d.now.text);
        assert_eq!(
            d.config().keymap.own(Mode::Viewer, &esc),
            Some(Command::Help)
        );
        // what it does at first needs no line
        d.set_keys(&does(Command::Quit)).unwrap();
        assert!(!d.now.text.lines().any(|l| l.starts_with("esc")));
        // j is `next` at first too: its line is no change of the user's
        d.set_keys(&[(Mode::Viewer, chord("j"), KeyTo::First)])
            .unwrap();
        assert_eq!(d.unsaved(), 1);
        let step = d.as_first(Door::Keys).unwrap();
        assert_eq!(step.config.keymap, Keymap::defaults());
        for (k, why) in [("super+a", "super+a"), ("#", "#")] {
            let said = d.set_keys(&[(Mode::Viewer, chord(k), KeyTo::Does(Command::Next))]);
            assert_eq!(
                said.err(),
                Some(format!("{why} never comes to blik")),
                "{k}"
            );
        }
    }

    #[test]
    fn a_key_can_go_from_one_command_to_another() {
        let mut d = of("");
        let k = chord("k");
        d.set_keys(&[(Mode::Viewer, k, KeyTo::Does(Command::Next))])
            .unwrap();
        assert_eq!(d.now.text, "[keys.viewer]\nk = \"next\"\n");
        d.set_keys(&[(Mode::Compare, chord("ctrl+k"), KeyTo::Does(Command::Quit))])
            .unwrap();
        assert!(d
            .now
            .text
            .ends_with("\n[keys.compare]\n\"ctrl+k\" = \"quit\"\n"));
        assert_eq!((d.unsaved(), d.count(Door::Keys)), (2, Some(2)));
        assert_eq!(rows(&d.take_back()), ["keys"]);
        assert_eq!((d.now.text.as_str(), d.unsaved()), ("", 0));
    }

    #[test]
    fn programs_are_counted_one_by_one() {
        let mut d =
            of("[open_with]\na = [\"a\"]\nb = [\"b\", \"{path}\"]\nc = [\"c\", \"{path}\"]\n");
        let had = d.programs();
        assert_eq!(had[0].argv, ["a"]);
        let mut now = had.clone();
        now.swap(0, 1);
        let step = d.set_programs(now.clone()).unwrap();
        assert_eq!((rows(&step), d.unsaved()), (vec!["open_with"], 1));
        assert_eq!(step.config.open_with[0].name, "b");
        // the picture is said where a record is touched anyway
        now[1].name = "A".into();
        now.push(Program {
            was: None,
            name: " d ".into(),
            argv: vec!["d".into()],
            copy: EditCopy::Same,
        });
        let step = d.set_programs(now.clone()).unwrap();
        assert_eq!(step.config.open_with[1].argv, ["a", "{path}"]);
        assert_eq!(step.config.open_with[3].name, "d");
        assert_eq!(d.unsaved(), 3);
        now[3].name = "b".into();
        assert!(d
            .set_programs(now.clone())
            .err()
            .unwrap()
            .contains("already"));
        now[3].argv.clear();
        assert!(d.set_programs(now).err().unwrap().contains("missing"));
        assert_eq!(d.unsaved(), 3, "a refusal changes nothing");
        d.set_programs(had).unwrap();
        assert_eq!(d.unsaved(), 0);
        d.as_first(Door::OpenWith).unwrap();
        assert_eq!((d.unsaved(), d.programs().len()), (3, 0));
    }

    /// T-639: the editor takes no program whose shell would read a file's name. One that the file has already is not listed,
    /// and its line stays.
    #[test]
    fn a_program_that_gives_a_shell_the_name_is_refused() {
        let mut d = of("[open_with]\nold = [\"sh\", \"-c\", \"tool {path}\"]\n");
        let new = |argv: &[&str]| Program {
            was: None,
            name: "new".into(),
            argv: argv.iter().map(|a| a.to_string()).collect(),
            copy: EditCopy::Same,
        };
        assert!(d.programs().is_empty());
        let try_it = |d: &mut Draft, argv: &[&str]| d.set_programs(vec![new(argv)]).err();
        let why = try_it(&mut d, &["sh", "-c", "tool '{path}'"]).unwrap();
        assert!(why.starts_with("new: ") && why.contains("shell"), "{why}");
        // the picture comes last when no word names it: here that is the shell's text
        assert!(try_it(&mut d, &["sh", "-c"]).is_some());
        assert_eq!(d.unsaved(), 0);
        assert_eq!(try_it(&mut d, &["tool", "--file={path}"]), None);
        assert_eq!(d.unsaved(), 1);
        assert!(d.now.text.contains("old = [\"sh\""), "{}", d.now.text);
    }

    #[test]
    fn what_is_behind_the_doors_is_saved_with_the_rest() {
        let dir = scratch("own-save");
        let file = dir.join("config.toml");
        std::fs::write(&file, DEFAULT_CONFIG).unwrap();
        let mut d = Draft::open(Some(&file)).unwrap();
        d.set_color("mark", Some([9, 9, 9])).unwrap();
        d.set_folder(7, "/seven").unwrap();
        d.set_keys(&[(Mode::Grid, chord("k"), KeyTo::Nothing)])
            .unwrap();
        d.set_programs(vec![Program {
            was: None,
            name: "GIMP".into(),
            argv: vec!["gimp".into(), "{path}".into()],
            copy: EditCopy::Off,
        }])
        .unwrap();
        assert_eq!(d.unsaved(), 4);
        // another program writes the file while the window is open
        let more = format!("{DEFAULT_CONFIG}\n[keys.tiles]\nx = \"help\"\n");
        std::fs::write(&file, more).unwrap();
        d.save().unwrap();
        assert_eq!((d.unsaved(), d.programs()[0].was.is_some()), (0, true));
        let read = Draft::open(Some(&file)).unwrap().config();
        assert_eq!(read.palette.mark, [9, 9, 9]);
        assert_eq!(read.targets[6], Some("/seven".into()));
        assert_eq!(read.keymap.own(Mode::Grid, &chord("k")), None);
        assert!(read.keymap.own(Mode::Tiles, &chord("x")).is_some());
        assert_eq!(read.open_with[0].name, "GIMP");
        for door in [Door::Colors, Door::Targets, Door::OpenWith, Door::Keys] {
            d.as_first(door).unwrap();
        }
        assert_eq!(d.unsaved(), 5);
        d.save().unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.lines().count(), DEFAULT_CONFIG.lines().count() + 2);
    }
}
