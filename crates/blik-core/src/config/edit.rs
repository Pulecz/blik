//! One setting of config.toml changed by blik itself, for the settings window (T-627, D-518). The file is the user's: only
//! the bytes of the changed value change, a new line goes under its commented default, and the new text is read back before
//! anybody writes it. Taking a setting out again gives the file as it was.

use super::strict::KNOWN_TABLES;
use super::write::{template_here, told_template, write_new};
use crate::DEFAULT_CONFIG;
use std::ops::Range;
use std::path::Path;
use toml::de::{DeTable, DeValue};
use toml::Value;

/// What blik says of a setting it cannot change where it stands.
pub const BY_HAND: &str = "blik cannot change it where it stands in the file; change it there";

/// The settings whose line in the template is an example: without one blik does something no value says.
const EXAMPLES: &[(&str, &str)] = &[("grid", "shape")];

/// What a setting is without a line in the file; `None` where nothing stands for it.
pub fn default_of(section: &str, name: &str) -> Option<Value> {
    let words = |w: &[&str]| Value::Array(w.iter().map(|s| Value::from(*s)).collect());
    match (section, name) {
        // each system has its own
        ("clipboard", "image_command") => {
            return Some(words(crate::clipboard::DEFAULT_IMAGE_COMMAND));
        }
        ("clipboard", "text_command") => {
            return Some(words(crate::clipboard::DEFAULT_TEXT_COMMAND));
        }
        _ if EXAMPLES.contains(&(section, name)) => return None,
        _ => {}
    }
    let all = blocks(DEFAULT_CONFIG);
    let block = all.iter().find(|b| b.name == section)?;
    let (_, said) = commented(DEFAULT_CONFIG, &block.lines, name)?;
    toml::from_str::<toml::Table>(&said).ok()?.remove(name)
}

/// Every setting blik reads that is one value: its table and its name, in the parser's order.
pub fn every_setting() -> impl Iterator<Item = (&'static str, &'static str)> {
    KNOWN_TABLES
        .iter()
        .flat_map(|(table, keys)| keys.iter().map(|(key, _)| (*table, *key)))
}

/// `text` with the setting `name` of `[section]` as `value`, or with `None` taken out so that blik's default counts.
pub fn change(
    text: &str,
    section: &str,
    name: &str,
    value: Option<&Value>,
) -> Result<String, String> {
    change_in(text, &[section], name, value)
}

/// The same in a table of a table: `["keys", "viewer"]` is `[keys.viewer]`.
pub fn change_in(
    text: &str,
    path: &[&str],
    name: &str,
    value: Option<&Value>,
) -> Result<String, String> {
    let doc = DeTable::parse(text).map_err(|e| format!("it has an error: {}", e.message()))?;
    let mut table = Some(doc.get_ref());
    for part in path {
        let inner = table.and_then(|t| t.iter().find(|(k, _)| k.get_ref() == part));
        table = match inner.map(|(_, v)| v.get_ref()) {
            None => None,
            Some(DeValue::Table(t)) => Some(t),
            Some(_) => return Err(BY_HAND.into()),
        };
    }
    let section = path.join(".");
    // where each setting of the table stands: its name, then its value
    let places: Vec<(&str, Range<usize>, Range<usize>)> = table
        .into_iter()
        .flat_map(|t| t.iter())
        .map(|(k, v)| (k.get_ref().as_ref(), k.span(), v.span()))
        .collect();
    let there = places.iter().find(|(k, ..)| *k == name);
    let tries = match (value, there) {
        (None, None) => return Ok(text.to_string()),
        (Some(v), Some((.., at))) => {
            let mut new = text.to_string();
            new.replace_range(at.clone(), &v.to_string());
            vec![new]
        }
        (Some(v), None) => {
            let ends: Vec<usize> = places.iter().map(|(.., at)| at.end).collect();
            added(
                text,
                path,
                &format!("{} = {v}", key_text(name)),
                name,
                &ends,
            )
        }
        (None, Some((_, key, at))) => {
            taken(text, &section, name, key, at, places.len() == 1).map_or(Vec::new(), |t| vec![t])
        }
    };
    tries
        .into_iter()
        .find(|new| says_only(text, new, path, name, value))
        .ok_or_else(|| BY_HAND.into())
}

/// `name` as a key of the file: bare where it can be, else in quotes. The toml crate's own text of a string can be one over
/// several lines, which a key cannot be.
pub(super) fn key_text(name: &str) -> String {
    let bare = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
    if !name.is_empty() && name.bytes().all(bare) {
        return name.to_string();
    }
    let mut out = String::from("\"");
    for c in name.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Whether `written`, the left side of a line, is the key `name`.
fn is_key(written: &str, name: &str) -> bool {
    let written = written.trim();
    let quoted = |q: char| written.strip_prefix(q).and_then(|w| w.strip_suffix(q));
    written == name || written == key_text(name) || quoted('"').or(quoted('\'')) == Some(name)
}

/// `text` with the line `line` in `[section]`: under the commented default, else after the table's last setting, whose values
/// end at `ends`. A table that is only a comment wakes. Where that says anything else, the table comes at the file's end.
pub(super) fn added(
    text: &str,
    path: &[&str],
    line: &str,
    name: &str,
    ends: &[usize],
) -> Vec<String> {
    let section = path.join(".");
    let stop = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let open = |t: &str| !t.is_empty() && !t.ends_with('\n');
    let all = blocks(text);
    let mut here = all.iter().filter(|b| b.name == section);
    let block = here
        .clone()
        .find(|b| b.live)
        .or_else(|| here.find(|b| !b.live));
    let within = block.map(|b| {
        let last = ends.iter().filter(|e| b.lines.contains(e)).max();
        let at = match commented(text, &b.lines, name) {
            Some((twin, _)) => twin.end,
            None => last.map_or(b.head.end, |e| line_end(text, *e)),
        };
        let mut new = text.to_string();
        let before = if open(text.get(..at).unwrap_or_default()) {
            stop
        } else {
            ""
        };
        new.insert_str(at, &format!("{before}{line}{stop}"));
        if !b.live {
            new.replace_range(b.head.clone(), &awake(text, &b.head));
        }
        new
    });
    let mut end = text.to_string();
    if open(text) {
        end.push_str(stop);
    }
    if !text.is_empty() {
        end.push_str(stop);
    }
    let head: Vec<String> = path.iter().map(|p| key_text(p)).collect();
    end.push_str(&format!("[{}]{stop}{line}{stop}", head.join(".")));
    within.into_iter().chain([end]).collect()
}

/// `text` without the setting that stands at `key` and `at`; the default's comment takes its place where the file has none.
/// With the `last` setting of a table that came from the template its head is a comment again.
fn taken(
    text: &str,
    section: &str,
    name: &str,
    key: &Range<usize>,
    at: &Range<usize>,
    last: bool,
) -> Option<String> {
    let start = text.get(..key.start)?.rfind('\n').map_or(0, |i| i + 1);
    let end = line_end(text, at.end);
    // `view.sort = ...` or a table in one line
    if !text.get(start..key.start)?.trim().is_empty() {
        return None;
    }
    // the user's own words behind the value stay
    let note = !text.get(at.end..end)?.trim().is_empty();
    let all = blocks(text);
    let block = all.iter().find(|b| b.lines.contains(&start));
    let twin = block.and_then(|b| commented(text, &b.lines, name));
    let mut new = text.to_string();
    match default_of(section, name) {
        Some(d) if note || twin.is_none() => {
            new.replace_range(start..at.end, &format!("# {} = {d}", key_text(name)));
        }
        _ => new.replace_range(start..end, ""),
    }
    if let Some(b) = block.filter(|b| last && b.live && b.name == section && b.is_ours(text)) {
        new.insert_str(b.head.start, "# ");
    }
    Some(new)
}

/// Whether `new` is `old` with that one setting changed and nothing else.
fn says_only(old: &str, new: &str, path: &[&str], name: &str, value: Option<&Value>) -> bool {
    let read = |t: &str| toml::from_str::<toml::Table>(t).ok();
    let (Some(mut want), Some(mut got)) = (read(old), read(new)) else {
        return false;
    };
    let Some(table) = table_at(&mut want, path) else {
        return false;
    };
    match value {
        Some(v) => drop(table.insert(name.to_string(), v.clone())),
        None => drop(table.remove(name)),
    }
    // a head without a setting says nothing, whether it is there or not
    table_at(&mut got, path).is_some() && want == got
}

/// The table at `path`, made where there is none; `None` where something else has its name.
pub(super) fn table_at<'a>(
    table: &'a mut toml::Table,
    path: &[&str],
) -> Option<&'a mut toml::Table> {
    let empty = || Value::Table(Default::default());
    path.iter().try_fold(table, |t, part| {
        t.entry(*part).or_insert_with(empty).as_table_mut()
    })
}

/// A table of the file: its head and its lines up to the next table. One that is only a comment counts, as the template's.
pub(super) struct Block {
    pub(super) name: String,
    pub(super) live: bool,
    pub(super) head: Range<usize>,
    pub(super) lines: Range<usize>,
}

impl Block {
    /// Whether it came from the template: commented settings stand in it, and its head may sleep with them.
    pub(super) fn is_ours(&self, text: &str) -> bool {
        let like_ours = |l: &str| uncommented(l).is_some_and(|l| l.contains(" = "));
        text.get(self.lines.clone())
            .is_some_and(|t| t.lines().any(like_ours))
    }
}

pub(super) fn blocks(text: &str) -> Vec<Block> {
    let mut all: Vec<Block> = Vec::new();
    let mut at = 0;
    for line in text.split_inclusive('\n') {
        let head = at..at + line.len();
        at = head.end;
        let (live, said) = match uncommented(line) {
            Some(said) => (false, said),
            None => (true, line),
        };
        let Some(name) = name_of(said) else {
            continue;
        };
        if let Some(b) = all.last_mut() {
            b.lines.end = head.start;
        }
        all.push(Block {
            name,
            live,
            lines: head.start..text.len(),
            head,
        });
    }
    all
}

/// The name in a line that is the head of a table and nothing else, its parts with a point between them.
fn name_of(line: &str) -> Option<String> {
    if !line.trim_start().starts_with('[') {
        return None;
    }
    let mut table = toml::from_str::<toml::Table>(line).ok()?;
    let mut parts = Vec::new();
    while let Some((name, inner)) = table.into_iter().next() {
        parts.push(name);
        table = match inner {
            Value::Table(t) => t,
            _ => break,
        };
    }
    (!parts.is_empty()).then(|| parts.join("."))
}

/// What a comment says without its `#`; `None` for a line that is none. The template's words have two of them, and with
/// one gone they are still a comment.
pub(super) fn uncommented(line: &str) -> Option<&str> {
    let said = line.trim_start().strip_prefix('#')?;
    Some(said.strip_prefix(' ').unwrap_or(said))
}

/// The head at `head` without its `#`.
fn awake(text: &str, head: &Range<usize>) -> String {
    let line = text.get(head.clone()).unwrap_or_default();
    uncommented(line).unwrap_or(line).to_string()
}

/// The commented lines `# name = ...` among `within`, and what they say; a list can go over several lines.
fn commented(text: &str, within: &Range<usize>, name: &str) -> Option<(Range<usize>, String)> {
    let mut lines = text.get(within.clone())?.split_inclusive('\n');
    let mut at = within.start;
    while let Some(line) = lines.next() {
        let start = at;
        at += line.len();
        let Some(said) = uncommented(line) else {
            continue;
        };
        if said.split_once('=').is_none_or(|(k, _)| !is_key(k, name)) {
            continue;
        }
        let one = (start..at, said.to_string());
        let mut whole = said.to_string();
        while toml::from_str::<toml::Table>(&whole).is_err() {
            let Some((line, more)) = lines.next().and_then(|l| Some((l, uncommented(l)?))) else {
                return Some(one);
            };
            whole.push_str(more);
            at += line.len();
        }
        return Some((start..at, whole));
    }
    None
}

/// The end of the line `at` is in, its line break with it.
pub(super) fn line_end(text: &str, at: usize) -> usize {
    let rest = text.get(at..).unwrap_or_default();
    rest.find('\n').map_or(text.len(), |i| at + i + 1)
}

/// Makes `edit` to the text of the config `file`: read, changed, written beside it and renamed over it, so a crash leaves
/// the old one. A link to it stays one, its rights stay, and what another program writes meanwhile is read again. Without
/// a file the template comes first, as at blik's first start.
pub fn write(file: &Path, edit: impl Fn(&str) -> Result<String, String>) -> Result<(), String> {
    let name = file
        .file_name()
        .unwrap_or(file.as_os_str())
        .to_string_lossy();
    let not = |why: String| format!("{name} is not written: {why}");
    if let Err(e) = std::fs::symlink_metadata(file) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(not(e.to_string()));
        }
        let text = edit(&template_here()).map_err(not)?;
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)
                .map_err(|e| format!("{} cannot be made: {e}", dir.display()))?;
        }
        write_new(file, &text).map_err(|e| not(e.to_string()))?;
        told_template(file);
        return Ok(());
    }
    let real = std::fs::canonicalize(file).map_err(|e| not(e.to_string()))?;
    for _ in 0..5 {
        let old = crate::os::read_text(&real).map_err(|e| not(e.to_string()))?;
        let new = edit(&old).map_err(not)?;
        if new == old {
            return Ok(());
        }
        let unchanged = || crate::os::read_text(&real).is_ok_and(|now| now == old);
        if crate::os::replace_own(&real, &new, unchanged).map_err(|e| not(e.to_string()))? {
            return Ok(());
        }
    }
    Err(not("another program keeps writing it".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::Scratch;

    fn v(text: &str) -> Value {
        let mut table: toml::Table = toml::from_str(&format!("v = {text}")).unwrap();
        table.remove("v").unwrap()
    }

    /// Rules 26, 37 and 38 on the file blik writes itself: one new line under its commented default, the table's head awake,
    /// and the file as it was once the setting is taken out.
    #[test]
    fn every_setting_goes_into_the_template_and_out_of_it() {
        let text = DEFAULT_CONFIG;
        for (section, name) in every_setting() {
            let at = format!("[{section}] {name}");
            let value = default_of(section, name).unwrap_or_else(|| v("\"x\""));
            let new =
                change(text, section, name, Some(&value)).unwrap_or_else(|e| panic!("{at}: {e}"));
            let line = format!("{name} = {value}");
            let (mut was, mut now) = (text.lines(), new.lines());
            let mut differ = Vec::new();
            let mut old = was.next();
            for l in now.by_ref() {
                if Some(l) == old {
                    old = was.next();
                } else if old == Some(format!("# {l}").as_str()) {
                    differ.push(l);
                    old = was.next();
                } else {
                    differ.push(l);
                }
            }
            assert_eq!(old, None, "{at}: every old line is there");
            assert_eq!(differ, [format!("[{section}]"), line], "{at}");
            assert_eq!(
                change(&new, section, name, None).as_deref(),
                Ok(text),
                "{at} is taken out"
            );
        }
    }

    /// The template's comments and the parser agree on what counts without a line.
    #[test]
    fn a_default_set_by_hand_changes_nothing() {
        let builtin = super::super::parse("", "t");
        for (section, name) in every_setting() {
            let Some(value) = default_of(section, name) else {
                continue;
            };
            let text = format!("[{section}]\n{name} = {value}\n");
            let mut set = super::super::parse(&text, "t");
            assert_eq!(set.warnings, builtin.warnings, "[{section}] {name}");
            // these also keep whether the user said it: without a word the build picks its own renderer
            set.perf_renderer = builtin.perf_renderer;
            set.sheet = builtin.sheet.clone();
            set.video_single_ui_named = builtin.video_single_ui_named;
            // a hash map prints in an order of its own
            set.keymap = builtin.keymap.clone();
            assert_eq!(
                format!("{set:?}"),
                format!("{builtin:?}"),
                "[{section}] {name}"
            );
        }
    }

    #[test]
    fn two_settings_of_one_table_and_the_head_stays_until_the_last_is_out() {
        let text = DEFAULT_CONFIG;
        let one = change(text, "view", "sort", Some(&v("\"size\""))).unwrap();
        let two = change(&one, "view", "hdr", Some(&v("\"off\""))).unwrap();
        assert!(
            two.contains("\n[view]\n# sort = \"natural\"\nsort = \"size\"\n"),
            "{two}"
        );
        // a table that is still a comment lies between: the new line stays with its own
        let three = change(&two, "tree", "width", Some(&v("400"))).unwrap();
        assert!(three.contains("# width = 300\nwidth = 400\n"));
        let back = change(&three, "view", "sort", None).unwrap();
        assert!(back.contains("\n[view]\n# sort = \"natural\"\n# sort_reverse"));
        let back = change(&back, "tree", "width", None).unwrap();
        assert_eq!(change(&back, "view", "hdr", None).as_deref(), Ok(text));
    }

    #[test]
    fn a_users_own_file_keeps_its_shape() {
        let own = "[view] # mine\n  sort   =  \"size\"   # by weight\nrecursive = true\n\n[targets]\n1 = \"~/a\"";
        let on = change(own, "view", "sort", Some(&v("\"name\""))).unwrap();
        assert_eq!(on, own.replace("\"size\" ", "\"name\" "));
        // the words behind the value stay, behind the default
        assert_eq!(
            change(&on, "view", "sort", None).unwrap(),
            own.replace("  sort   =  \"size\"", "# sort = \"natural\"")
        );
        // no comment to go under: after the table's last setting; the head stays, nobody's template
        let two = change(own, "view", "hdr", Some(&v("\"off\""))).unwrap();
        assert_eq!(
            two,
            own.replace("recursive = true\n", "recursive = true\nhdr = \"off\"\n")
        );
        // a table that is not there, in a file whose last line is open
        assert_eq!(
            change(own, "grid", "cell", Some(&v("200"))).unwrap(),
            format!("{own}\n\n[grid]\ncell = 200\n")
        );
        assert_eq!(
            change("", "grid", "cell", Some(&v("200"))).unwrap(),
            "[grid]\ncell = 200\n"
        );
        // a list over several lines
        let list = "[info]\nfields = [\n  \"name\", # first\n  \"size\",\n]\nshows = \"short\"\n";
        assert_eq!(
            change(list, "info", "fields", Some(&v("[\"dims\"]"))).unwrap(),
            "[info]\nfields = [\"dims\"]\nshows = \"short\"\n"
        );
    }

    #[test]
    fn what_the_user_wrote_around_a_setting_stays() {
        // no comment of a template in the table: its head is the user's own and stays
        let own = "[view]\nsort = \"size\"\n";
        assert_eq!(
            change(own, "view", "sort", None).unwrap(),
            "[view]\n# sort = \"natural\"\n"
        );
        // words behind the value stay, though the default stands above
        let own = "[view]\n# sort = \"natural\"\nsort = \"size\"  # by weight\nhdr = \"off\"\n";
        assert_eq!(
            change(own, "view", "sort", None).unwrap(),
            own.replace("sort = \"size\"", "# sort = \"natural\"")
        );
        // words are not a default to go under
        let own = "[view]\n## sort = the order\n\n# a line\nhdr = \"off\"\n";
        assert_eq!(
            change(own, "view", "sort", Some(&v("\"size\""))).unwrap(),
            format!("{own}sort = \"size\"\n")
        );
    }

    #[test]
    fn a_list_goes_under_the_whole_of_its_default() {
        let all = default_of("info", "full_fields").unwrap();
        assert_eq!(all.as_array().unwrap().len(), 21);
        let set = v("[\"name\"]");
        let new = change(DEFAULT_CONFIG, "info", "full_fields", Some(&set)).unwrap();
        assert!(new.contains("\"plugins\"]\nfull_fields = [\"name\"]\n"));
    }

    /// Notepad writes CR and LF: a new line ends as the others do.
    #[test]
    fn line_ends_stay() {
        let own = "[view]\r\nsort = \"size\"\r\n# hdr = \"auto\"\r\n[grid]\r\ncell = 200\r\n";
        let on = change(own, "view", "hdr", Some(&v("\"off\""))).unwrap();
        assert_eq!(
            on,
            own.replace("\"auto\"\r\n", "\"auto\"\r\nhdr = \"off\"\r\n")
        );
        assert_eq!(change(&on, "view", "hdr", None).as_deref(), Ok(own));
        let end = change(own, "tree", "width", Some(&v("400"))).unwrap();
        assert_eq!(end, format!("{own}\r\n[tree]\r\nwidth = 400\r\n"));
    }

    /// A head the user commented out inside another table would take that table's settings with it when it wakes.
    #[test]
    fn a_head_that_would_take_others_along_stays_asleep() {
        let own = "[ui]\n# [view]\ntheme = \"black\"\n";
        assert_eq!(
            change(own, "view", "sort", Some(&v("\"size\""))).unwrap(),
            format!("{own}\n[view]\nsort = \"size\"\n")
        );
    }

    /// What it cannot do right it leaves alone, and says so.
    #[test]
    fn a_file_it_cannot_change_stays() {
        for text in [
            "view.sort = \"size\"\n",
            "view = { sort = \"size\", recursive = true }\n",
        ] {
            assert_eq!(
                change(text, "view", "sort", None),
                Err(BY_HAND.to_string()),
                "{text}"
            );
            assert_eq!(
                change(text, "view", "hdr", Some(&v("\"off\""))),
                Err(BY_HAND.to_string()),
                "{text}"
            );
            assert!(change(text, "view", "sort", Some(&v("\"name\""))).is_ok());
        }
        assert_eq!(
            change("view = 3\n", "view", "sort", Some(&v("\"name\""))),
            Err(BY_HAND.to_string())
        );
        let broken = change("[view\n", "view", "sort", Some(&v("\"name\""))).unwrap_err();
        assert!(broken.starts_with("it has an error"), "{broken}");
        // a head inside a text is no head
        let text = "[organize]\nrename_pattern = '''\n[view]\n'''\n";
        let on = change(text, "view", "sort", Some(&v("\"name\"")));
        assert_eq!(on, Ok(format!("{text}\n[view]\nsort = \"name\"\n")));
    }

    #[test]
    fn a_path_with_backslashes_and_quotes_comes_back_as_it_was_typed() {
        for path in [
            r"C:\new\table",
            "it's",
            "say \"so\"",
            "a'b\"c",
            "caf\u{e9} \u{2605}",
        ] {
            let new = change("", "batch", "export_dir", Some(&Value::from(path))).unwrap();
            assert_eq!(
                super::super::parse(&new, "t").batch.export_dir,
                path,
                "{new}"
            );
        }
    }

    /// Rules 40, 41 and 44: through a link, with its rights, after another program's write, and with no file at all.
    #[test]
    fn the_file_is_written_whole_through_its_link_and_read_again() {
        let dir = Scratch::new("config", "edit");
        let real = dir.join("dotfiles.toml");
        #[cfg(unix)]
        let file = {
            crate::testutil::file_with_mode(&real, 0o660, b"[view]\nsort = \"size\"\n");
            let link = dir.join("config.toml");
            std::os::unix::fs::symlink(&real, &link).unwrap();
            link
        };
        #[cfg(windows)]
        let file = {
            std::fs::write(&real, "[view]\nsort = \"size\"\n").unwrap();
            real.clone()
        };
        let first = std::cell::Cell::new(true);
        write(&file, |t| {
            if first.take() {
                std::fs::write(&real, "[view]\nsort = \"size\"\nrecursive = true\n").unwrap();
            }
            change(t, "view", "sort", Some(&v("\"name\"")))
        })
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&real).unwrap(),
            "[view]\nsort = \"name\"\nrecursive = true\n"
        );
        #[cfg(unix)]
        {
            assert!(file.is_symlink());
            assert_eq!(crate::testutil::mode_of(&real), 0o660);
        }
        let left = std::fs::read_dir(&*dir).unwrap().count();
        assert_eq!(left, if cfg!(unix) { 2 } else { 1 }, "nothing beside it");
    }

    #[test]
    fn a_write_that_cannot_be_leaves_the_file_and_says_why() {
        let dir = Scratch::new("config", "edit-refused");
        let file = dir.join("config.toml");
        std::fs::write(&file, "[view]\nsort = \"size\"\n").unwrap();
        let mut rights = std::fs::metadata(&file).unwrap().permissions();
        rights.set_readonly(true);
        std::fs::set_permissions(&file, rights).unwrap();
        let set = |t: &str| change(t, "view", "sort", Some(&v("\"name\"")));
        let said = write(&file, set).unwrap_err();
        assert!(said.starts_with("config.toml is not written: "), "{said}");
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "[view]\nsort = \"size\"\n"
        );
        assert_eq!(std::fs::read_dir(&*dir).unwrap().count(), 1);
        // one that is never at rest
        let busy = dir.join("busy.toml");
        std::fs::write(&busy, "").unwrap();
        let n = std::cell::Cell::new(0);
        let said = write(&busy, |t| {
            n.set(n.get() + 1);
            std::fs::write(&busy, "#\n".repeat(n.get())).unwrap();
            set(t)
        })
        .unwrap_err();
        assert!(said.contains("another program keeps writing it"), "{said}");
        #[cfg(unix)]
        {
            let said = write(Path::new("/dev/null"), set).unwrap_err();
            assert!(said.contains("not a regular file"), "{said}");
        }
    }

    #[test]
    fn without_a_file_the_template_comes_first() {
        let dir = Scratch::new("config", "edit-new");
        let file = dir.join("blik").join("config.toml");
        write(&file, |t| change(t, "view", "sort", Some(&v("\"size\"")))).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("\n[view]\n# sort = \"natural\"\nsort = \"size\"\n"));
        let cfg = super::super::parse(&text, "t");
        assert_eq!(cfg.sort, crate::scan::SortKey::Size);
        assert!(cfg.warnings.is_empty() && cfg.errors.is_empty());
    }
}
