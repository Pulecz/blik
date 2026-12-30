//! What the settings window changed and has not saved yet (T-627, D-518). Its only state is the text of config.toml: a change
//! makes a new text, and that is read as a start would read it, so the window can hold no value the file could not.

mod own;

pub use own::{as_written, Folder, KeyTo};

use super::edit;
use super::pages::{self, same, Control, Door, Row};
use super::settings::LoadedConfig;
use super::write::template_here;
use own::Own;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use toml::Value;

/// One setting with its new value; `None` takes its line out of the file.
type Change = (&'static Row, Option<Value>);

pub struct Draft {
    /// `None`: this system has no folder for it.
    file: Option<PathBuf>,
    /// The file as it was read last, or the template where there is none.
    saved: Text,
    /// The same with the changes in it.
    now: Text,
    changes: Vec<Change>,
    /// The changes behind the doors.
    own: Vec<Own>,
    /// The folders behind the keys 1 to 9 as they are in the running window: the tree sets them too.
    folders: Folders,
}

/// The folders of the keys 1 to 9.
type Folders = [Option<PathBuf>; 9];

/// A text of config.toml and its values.
#[derive(Clone)]
struct Text {
    text: String,
    table: toml::Table,
}

impl Text {
    fn new(text: String) -> Result<Text, String> {
        let table = toml::from_str(&text).map_err(|e| e.message().to_string())?;
        Ok(Text { text, table })
    }

    fn value(&self, row: &Row) -> Option<Value> {
        let (table, name) = row.place()?;
        self.table.get(table)?.get(name).cloned()
    }

    /// What counts: the file's value or else the default.
    fn counts(&self, row: &Row) -> Option<Value> {
        self.value(row).or_else(|| row.default())
    }
}

/// What a step in the window did: the settings that are other than before it, and all of them as they are now.
pub struct Step {
    pub config: LoadedConfig,
    pub rows: Vec<&'static Row>,
}

impl Draft {
    /// The settings of `file` as it is now.
    pub fn open(file: Option<&Path>) -> Result<Draft, String> {
        let text = match file.map(crate::os::read_text) {
            None => template_here(),
            Some(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => template_here(),
            Some(text) => text.map_err(|e| e.to_string())?,
        };
        let draft = Self::of(file.map(Path::to_path_buf), text)?;
        match draft.config().errors.first() {
            // what stops a start is no ground to build on
            Some(error) => Err(reason(error)),
            None => Ok(draft),
        }
    }

    fn of(file: Option<PathBuf>, text: String) -> Result<Draft, String> {
        let saved = Text::new(text)?;
        Ok(Draft {
            file,
            now: saved.clone(),
            folders: own::folders_in(&saved.table),
            saved,
            changes: Vec::new(),
            own: Vec::new(),
        })
    }

    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// The settings with the changes, as a start would have them.
    pub fn config(&self) -> LoadedConfig {
        LoadedConfig {
            targets: self.folders_now(),
            ..self.read(&self.now.text)
        }
    }

    fn read(&self, text: &str) -> LoadedConfig {
        let themes = self.themes();
        let mut read = super::parse_in(text, "", themes.as_deref());
        read.themes_dir = themes;
        read.path.clone_from(&self.file);
        read.file.clone_from(&self.file);
        read
    }

    /// The folder with the user's own themes.
    pub fn themes(&self) -> Option<PathBuf> {
        Some(self.file.as_ref()?.parent()?.join("themes"))
    }

    /// What `row` is now: changed, from the file, or blik's default.
    pub fn value(&self, row: &Row) -> Option<Value> {
        self.now.counts(row)
    }

    /// Whether it is changed and not saved.
    pub fn is_changed(&self, row: &Row) -> bool {
        match row.control {
            Control::Door(door) => self.own.iter().any(|o| o.door() == door),
            _ => self.changes.iter().any(|(r, _)| r.key == row.key),
        }
    }

    /// Whether it is neither blik's default nor what blik itself wrote into the first config.toml: `[perf] decode_max_mb` has a value
    /// for the machine there, and nobody chose it.
    pub fn is_own(&self, row: &Row) -> bool {
        static HERE: LazyLock<Option<Text>> = LazyLock::new(|| Text::new(template_here()).ok());
        if let Control::Door(door) = row.control {
            return self.count(door).is_some_and(|n| n > 0);
        }
        let Some(now) = self.now.value(row) else {
            return false;
        };
        let first = HERE.as_ref().and_then(|t| t.value(row));
        !row.default().is_some_and(|v| same(&v, &now)) && !first.is_some_and(|v| same(&v, &now))
    }

    /// How many settings are changed and not saved.
    pub fn unsaved(&self) -> usize {
        self.changes.len() + self.own.iter().map(|o| self.many(o)).sum::<usize>()
    }

    /// How many things of the user's own are behind `door`; `None` where config.toml does not say it.
    pub fn count(&self, door: Door) -> Option<usize> {
        let table = |name: &str| self.now.table.get(name).and_then(Value::as_table);
        let len = |name: &str| table(name).map_or(0, toml::Table::len);
        match door {
            Door::Colors => Some(len("colors")),
            Door::Targets => Some(self.folders_now().iter().flatten().count()),
            Door::OpenWith => Some(len("open_with")),
            Door::Keys => {
                let sets = table("keys").into_iter().flat_map(|t| t.values());
                Some(sets.filter_map(Value::as_table).map(toml::Table::len).sum())
            }
            Door::Icon => None,
        }
    }

    /// Changes `row`; `None` gives blik's default back. A value a start would not take changes nothing and says why.
    pub fn set(&mut self, row: &'static Row, value: Option<Value>) -> Result<Step, String> {
        self.step(vec![(row, value)], Vec::new())
    }

    /// The field of `row` with `typed` in it. An empty one is the default where the setting may not be empty.
    pub fn type_in(&mut self, row: &'static Row, typed: &str) -> Result<Step, String> {
        let value = row.control.typed(typed)?;
        let empty = typed.trim().is_empty();
        match self.set(row, Some(value)) {
            Err(_) if empty => self.set(row, None),
            done => done,
        }
    }

    /// blik's defaults for all of `rows`.
    pub fn defaults(
        &mut self,
        rows: impl IntoIterator<Item = &'static Row>,
    ) -> Result<Step, String> {
        self.step(rows.into_iter().map(|r| (r, None)).collect(), Vec::new())
    }

    /// The file's settings again.
    pub fn take_back(&mut self) -> Step {
        let before = self.held();
        self.now = self.saved.clone();
        self.changes.clear();
        self.own.clear();
        self.since(&before)
    }

    /// What counts now, to tell later what is other.
    fn held(&self) -> (Text, Folders) {
        (self.now.clone(), self.folders_now())
    }

    /// Writes the changes into the file as it is now, which another program may have changed meanwhile.
    pub fn save(&mut self) -> Result<Step, String> {
        let file = self
            .file
            .clone()
            .ok_or("this system names no folder for settings")?;
        edit::write(&file, |text| with(text, &self.changes, &self.own))?;
        let before = self.held();
        let folders = self.folders_now();
        *self = Self::open(Some(&file))?;
        self.folders = folders;
        Ok(self.since(&before))
    }

    /// The same settings from the file as it is now.
    pub fn again(&self) -> Result<Draft, String> {
        let mut new = Self::open(self.file.as_deref())?;
        let was = own::folders_in(&self.saved.table);
        for ((folder, was), now) in new.folders.iter_mut().zip(was).zip(&self.folders) {
            // what the tree has set stays before what the file says
            if was != *now {
                folder.clone_from(now);
            }
        }
        Ok(new)
    }

    fn step(&mut self, new: Vec<Change>, own: Vec<Own>) -> Result<Step, String> {
        let mut changes = self.changes.clone();
        for (row, value) in new {
            let value = value.filter(|v| !row.default().is_some_and(|d| same(&d, v)));
            changes.retain(|(r, _)| r.key != row.key);
            let counts = value.clone().or_else(|| row.default());
            if !alike(self.saved.counts(row).as_ref(), counts.as_ref()) {
                changes.push((row, value));
            }
        }
        let own = self.with_own(own);
        let now = Text::new(with(&self.saved.text, &changes, &own)?)?;
        let (was, read) = (self.config(), self.read(&now.text));
        // back to what the file says is no news either
        let file = std::cell::LazyCell::new(|| self.read(&self.saved.text));
        let in_file = |said: &String| file.warnings.contains(said) || file.errors.contains(said);
        let news = |said: &&String| {
            !was.warnings.contains(said) && !was.errors.contains(said) && !in_file(said)
        };
        if let Some(why) = read.errors.iter().chain(&read.warnings).find(news) {
            return Err(reason(why));
        }
        let before = self.held();
        (self.now, self.changes, self.own) = (now, changes, own);
        Ok(self.since(&before))
    }

    fn since(&self, before: &(Text, Folders)) -> Step {
        let (text, folders) = before;
        // as text: a table is like another one when only its order differs
        let said = |t: &Text, name: &str| t.table.get(name).map(Value::to_string);
        let other = |r: &&Row| match r.control {
            Control::Door(Door::Targets) => *folders != self.folders_now(),
            Control::Door(_) => said(text, r.key) != said(&self.now, r.key),
            _ => !alike(text.counts(r).as_ref(), self.now.counts(r).as_ref()),
        };
        Step {
            config: self.config(),
            rows: pages::all().map(|p| p.row).filter(other).collect(),
        }
    }
}

fn alike(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// `text` with every one of `changes` in it.
fn with(text: &str, changes: &[Change], own: &[Own]) -> Result<String, String> {
    let mut text = text.to_string();
    for (row, value) in changes {
        if let Some((table, name)) = row.place() {
            text = edit::change(&text, table, name, value.as_ref())
                .map_err(|e| format!("{}: {e}", row.in_file()))?;
        }
    }
    for o in own {
        text = o.put(&text)?;
    }
    Ok(text)
}

/// A warning of the reader as the reason of a refusal: without the file's name, the setting's, and what blik takes instead.
fn reason(said: &str) -> String {
    let said = said.strip_prefix("config:").unwrap_or(said).trim_start();
    let ends = [
        ", using ",
        " - using ",
        ", ignored",
        ", left out",
        "; using ",
    ];
    let end = ends.iter().filter_map(|e| said.rfind(e)).min();
    let said = said.get(..end.unwrap_or(said.len())).unwrap_or(said);
    // `[view] sort must be ...`, `[links] folders: ... is not ...`, `[info] unknown ...`
    let table = said.strip_prefix('[').and_then(|s| s.split_once("] "));
    let mut rest = table.map_or(said, |(_, rest)| rest);
    for (table, name) in edit::every_setting() {
        let here = said.strip_prefix(&format!("[{table}] ")).unwrap_or(said);
        let after = here.strip_prefix(name).unwrap_or(here);
        if after.len() < rest.len() && after.starts_with([' ', ':']) {
            rest = after;
        }
    }
    rest.trim_start_matches([':', ' ']).to_string()
}

#[cfg(test)]
mod tests {
    use super::super::tests::scratch;
    use super::*;

    fn row(key: &str) -> &'static Row {
        pages::all().find(|p| p.row.key == key).unwrap().row
    }

    pub(super) fn of(text: &str) -> Draft {
        Draft::of(None, text.to_string()).unwrap()
    }

    pub(super) fn keys(step: &Step) -> Vec<&'static str> {
        step.rows.iter().map(|r| r.key).collect()
    }

    #[test]
    fn a_change_is_there_at_once_and_marked_until_it_is_taken_back() {
        let mut d = of("[view]\nslideshow_secs = 6\n");
        let secs = row("view.slideshow_secs");
        assert!(d.is_own(secs) && !d.is_changed(secs));
        let step = d.set(secs, Some(Value::Float(9.0))).unwrap();
        assert_eq!(
            (step.config.slideshow_secs, keys(&step)),
            (9.0, vec!["view.slideshow_secs"])
        );
        assert!(d.is_changed(secs));
        // back to what the file says, by hand: nothing is left to save
        d.set(secs, Some(Value::Float(6.0))).unwrap();
        assert_eq!((d.unsaved(), d.is_changed(secs)), (0, false));
        // blik's own value: a change here, and no line in the file
        let step = d.set(secs, None).unwrap();
        assert_eq!(step.config.slideshow_secs, 4.0);
        assert!(d.is_changed(secs) && !d.is_own(secs));
        assert!(!d.now.text.contains("slideshow_secs = 6"));
        d.set(row("view.sort"), Some("size".into())).unwrap();
        assert_eq!(d.unsaved(), 2);
        let step = d.take_back();
        assert_eq!(step.config.slideshow_secs, 6.0);
        assert_eq!(keys(&step), ["view.sort", "view.slideshow_secs"]);
        assert_eq!(
            (d.unsaved(), d.now.text.as_str()),
            (0, "[view]\nslideshow_secs = 6\n")
        );
    }

    #[test]
    fn a_default_that_stands_in_the_file_is_no_change_and_not_own() {
        let mut d = of("[view]\nsort = \"natural\"\n");
        let sort = row("view.sort");
        assert!(!d.is_own(sort));
        d.set(sort, Some("size".into())).unwrap();
        d.set(sort, Some("natural".into())).unwrap();
        assert_eq!(d.unsaved(), 0);
        assert_eq!(keys(&d.defaults([sort]).unwrap()), [""; 0]);
        assert_eq!(d.unsaved(), 0);
        // picked by hand it is no line in the file either
        let mut d = of("[view]\nsort = \"size\"\n");
        d.set(sort, Some("natural".into())).unwrap();
        assert_eq!((d.now.value(sort), d.unsaved()), (None, 1));
    }

    #[test]
    fn a_refused_value_changes_nothing_and_says_what_is_allowed() {
        let mut d = of("");
        for (key, typed, why) in [
            ("view.slideshow_secs", "0", "a number from 0.1 to 86400"),
            ("cull.group_gap_s", "1.5", "a whole number from 0 to 86400"),
            (
                "edit.crop_aspect_ratios",
                "3:2, wide",
                "entry \"wide\" is not \"W:H\" (like \"3:2\")",
            ),
            (
                "sheet.ink",
                "red",
                "must be a \"R,G,B\" or \"#rrggbb\" string",
            ),
            ("links.folders", "here", "'here' is not a whole path"),
            ("cull.companion_exts", "xmp, jpg", "'jpg' is an image type"),
        ] {
            let said = d.type_in(row(key), typed).err();
            assert_eq!(said.as_deref(), Some(why), "{key}");
            assert_eq!((d.unsaved(), d.now.text.as_str()), (0, ""), "{key}");
        }
        for (key, typed) in [
            ("info.fields", "name, no-such-field"),
            ("collage.layouts", "grid, round"),
            ("grid.name_format", "{nmae}"),
            ("organize.rename_pattern", "../{name}"),
            ("links.program", "ds --reveal"),
        ] {
            let said = d.type_in(row(key), typed).err().unwrap_or_default();
            assert!(!said.is_empty() && !said.contains("using"), "{key}: {said}");
            assert!(
                !said.starts_with(['[', ' ', ':']) && !said.contains("config"),
                "{key}: {said}"
            );
        }
    }

    /// What the file already has wrong is not the fault of the next change.
    #[test]
    fn an_old_warning_does_not_refuse_a_new_change() {
        let mut d = of("[view]\nsort = \"colour\"\n[perf]\ncache_mb = 1\n");
        d.set(row("view.sort_reverse"), Some(true.into())).unwrap();
        d.set(row("view.sort"), Some("name".into())).unwrap();
        assert_eq!(d.unsaved(), 2);
        assert_eq!(
            row("view.sort").control.words(Some(&"colour".into())),
            "colour"
        );
    }

    #[test]
    fn an_empty_field_is_the_default_where_it_may_not_be_empty() {
        let mut d = of("[collage]\nlayouts = [\"grid\"]\n[info]\nfields = [\"name\"]\n");
        d.type_in(row("collage.layouts"), " ").unwrap();
        assert!(!d.is_own(row("collage.layouts")));
        let step = d.type_in(row("info.fields"), "").unwrap();
        assert!(step.config.info_fields.is_empty() && d.is_own(row("info.fields")));
        d.type_in(row("organize.rename_pattern"), "{name}_x")
            .unwrap();
        let step = d.type_in(row("organize.rename_pattern"), "").unwrap();
        assert_eq!(keys(&step), ["organize.rename_pattern"]);
        assert!(!d.is_changed(row("organize.rename_pattern")));
    }

    #[test]
    fn defaults_for_all_leave_what_a_person_has_made() {
        let text = "[view]\nsort = \"size\"\n[colors]\ntext = \"#ffffff\"\n[targets]\n1 = \"/a\"\n2 = \"/b\"\n[keys.viewer]\nx = \"next\"\n[keys.grid]\ny = \"next\"\n[open_with]\ngimp = [\"gimp\"]\n";
        let mut d = of(text);
        for (door, n) in [
            (Door::Colors, 1),
            (Door::Targets, 2),
            (Door::Keys, 2),
            (Door::OpenWith, 1),
        ] {
            assert_eq!(d.count(door), Some(n), "{door:?}");
        }
        let step = d.defaults(pages::all().map(|p| p.row)).unwrap();
        assert_eq!((keys(&step), d.unsaved()), (vec!["view.sort"], 1));
        assert_eq!(d.count(Door::Targets), Some(2));
        assert!(!d.now.text.contains("size\""));
    }

    #[test]
    fn a_saved_draft_is_in_the_file_with_what_others_wrote_meanwhile() {
        let dir = scratch("draft");
        let file = dir.join("config.toml");
        // no file yet: the first save writes the template and the change
        let mut d = Draft::open(Some(&file)).unwrap();
        d.set(row("view.sort"), Some("size".into())).unwrap();
        assert!(!file.exists());
        d.save().unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\nsort = \"size\"\n") && text.contains("## "));
        assert_eq!(d.unsaved(), 0);
        // and out again: the template as it was
        d.set(row("view.sort"), None).unwrap();
        d.save().unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), template_here());
        // somebody else writes while the window is open
        d.set(row("view.sort"), Some("mtime".into())).unwrap();
        std::fs::write(&file, "# mine\n[tree]\nwidth = 340\n").unwrap();
        let step = d.save().unwrap();
        assert_eq!(step.config.tree_width, 340);
        assert!(keys(&step).contains(&"tree.width"));
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(
            text,
            "# mine\n[tree]\nwidth = 340\n\n[view]\nsort = \"mtime\"\n"
        );
        // a save that fails keeps the changes
        d.set(row("view.sort"), Some("size".into())).unwrap();
        std::fs::write(&file, "[tree\n").unwrap();
        assert!(d.save().err().unwrap().contains("it has an error"));
        assert_eq!((d.unsaved(), d.is_changed(row("view.sort"))), (1, true));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "[tree\n");
        assert!(Draft::open(Some(&file)).is_err());
        std::fs::write(&file, "[view]\nsrot = \"size\"\n").unwrap();
        let said = Draft::open(Some(&file)).err().unwrap();
        assert!(said.contains("srot"), "{said}");
        assert!(of("").save().is_err());
    }

    /// Rule 49 without a window: each setting to another value, written, read again, and back to the same file.
    #[test]
    fn every_setting_goes_into_the_file_and_out_of_it() {
        let dir = scratch("draft-each");
        let file = dir.join("config.toml");
        std::fs::write(&file, crate::DEFAULT_CONFIG).unwrap();
        let mut d = Draft::open(Some(&file)).unwrap();
        let rows = pages::all().map(|p| p.row).filter(|r| r.place().is_some());
        for row in rows {
            let now = d.value(row);
            let other = match row.control {
                Control::Switch(on, off) => {
                    row.control.picked(if row.control.is_on(now.as_ref()) {
                        off
                    } else {
                        on
                    })
                }
                Control::Number(s) => {
                    let n = now.as_ref().and_then(pages::number).unwrap();
                    let up = s.next(n, true);
                    Some(s.value(if up == n { s.next(n, false) } else { up }))
                }
                Control::Text(_) | Control::Names(_) | Control::Command(_) => {
                    let typed = match row.key {
                        "info.fields" | "info.full_fields" | "info.video_fields" => "name",
                        "collage.layouts" => "grid",
                        "edit.crop_aspect_ratios" => "5:4",
                        "cull.companion_exts" => "xmp",
                        "links.folders" if cfg!(windows) => "C:\\a, C:\\b c",
                        "links.folders" => "/a, /b c",
                        "links.program" => "ds --reveal {path}",
                        "clipboard.image_command" | "clipboard.text_command" => "xclip -i",
                        "batch.export_dir" => "/tmp/out",
                        k if k.ends_with("color") || k.starts_with("sheet.") => "#123456",
                        _ => "{name}_x",
                    };
                    row.control.typed(typed).ok()
                }
                _ => {
                    let words = row.control.choices().iter().map(|(w, _)| *w);
                    let now = row.control.text(now.as_ref());
                    let mut others = words.filter(|w| *w != now && !w.is_empty());
                    row.control.picked(others.next().unwrap())
                }
            };
            let step = d.set(row, other.clone());
            let step = step.unwrap_or_else(|e| panic!("{} = {other:?}: {e}", row.key));
            assert_eq!(keys(&step), [row.key]);
            d.save().unwrap();
            let again = Draft::open(Some(&file)).unwrap();
            assert!(
                alike(again.value(row).as_ref(), other.as_ref()),
                "{}",
                row.key
            );
            d.set(row, None).unwrap();
            d.save().unwrap();
            assert!(
                std::fs::read_to_string(&file).unwrap() == crate::DEFAULT_CONFIG,
                "{}",
                row.key
            );
        }
    }
}
