//! The records of `[open_with]` in the text of config.toml, for the settings window (T-632, D-524): changed, added, taken out
//! and put in another order. The order says which one `e` starts, and it is that of the file. A record stands on one line, over
//! several, or as a table `[open_with.NAME]`; it moves as a whole, with the user's own comment above it.

use super::edit::{self, blocks, key_text, line_end, uncommented, BY_HAND};
use crate::open_with::{self, EditCopy, Entry};
use std::ops::Range;
use toml::de::{DeTable, DeValue};
use toml::Value;

const TABLE: &str = "open_with";

/// One of the user's programs as the window has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// Its name in the file as it was opened; `None` for a new one.
    pub was: Option<String>,
    pub name: String,
    pub argv: Vec<String>,
    pub copy: EditCopy,
}

impl Program {
    fn is(&self, e: &Entry) -> bool {
        (&self.name, &self.argv, self.copy) == (&e.name, &e.argv, e.copy)
    }

    fn list(&self) -> Value {
        Value::Array(self.argv.iter().map(|a| Value::from(a.as_str())).collect())
    }

    fn value(&self) -> Value {
        let Some(copy) = word(self.copy) else {
            return self.list();
        };
        let record = [("command", self.list()), ("copy", copy)];
        Value::Table(
            record
                .map(|(k, v)| (k.to_string(), v))
                .into_iter()
                .collect(),
        )
    }
}

/// `copy = ...`; `None` where the picture itself is meant.
fn word(copy: EditCopy) -> Option<Value> {
    match copy {
        EditCopy::Off => None,
        EditCopy::Same => Some(true.into()),
        EditCopy::Png => Some("png".into()),
    }
}

/// The programs of a config as blik reads them.
pub(super) fn entries(table: &toml::Table) -> Vec<Entry> {
    let there = table.get(TABLE);
    there.map_or(Vec::new(), |v| {
        open_with::parse_config(v, "", &mut Vec::new())
    })
}

/// How a record stands in the file.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// `name = ["program", ...]`
    List,
    /// `name = { command = ..., copy = ... }`
    Line,
    /// `[open_with.name]`
    Table,
}

struct Record {
    name: String,
    form: Form,
    key: Range<usize>,
    value: Range<usize>,
    command: Option<Range<usize>>,
    copy: Option<Range<usize>>,
}

fn records(text: &str) -> Result<Vec<Record>, String> {
    let doc = DeTable::parse(text).map_err(|e| format!("it has an error: {}", e.message()))?;
    let mut tables = doc.get_ref().iter();
    let Some((_, all)) = tables.find(|(k, _)| k.get_ref() == TABLE) else {
        return Ok(Vec::new());
    };
    let DeValue::Table(all) = all.get_ref() else {
        return Err(BY_HAND.into());
    };
    let one = |(k, v): (&toml::Spanned<_>, &toml::Spanned<DeValue>)| {
        let name: &std::borrow::Cow<str> = k.get_ref();
        let mut r = Record {
            name: name.to_string(),
            form: Form::List,
            key: k.span(),
            value: v.span(),
            command: None,
            copy: None,
        };
        if let DeValue::Table(t) = v.get_ref() {
            let braces = text.get(v.span()).is_some_and(|t| t.starts_with('{'));
            r.form = if braces { Form::Line } else { Form::Table };
            for (k, v) in t.iter() {
                match k.get_ref().as_ref() {
                    "command" => r.command = Some(v.span()),
                    "copy" => r.copy = Some(v.span()),
                    _ => {}
                }
            }
        }
        r
    };
    Ok(all.iter().map(one).collect())
}

/// `text` with the programs `wanted`, in that order. `known` are the names the window was opened with: one of them that is not
/// wanted any more is taken out, and one that another program wrote meanwhile stays.
pub(super) fn with(text: &str, known: &[String], wanted: &[Program]) -> Result<String, String> {
    let gone = |name: &String| !wanted.iter().any(|p| p.was.as_ref() == Some(name));
    let mut new = text.to_string();
    for name in known.iter().filter(|n| gone(n)) {
        new = without(&new, name)?;
    }
    new = changed(&new, wanted)?;
    for p in wanted {
        if !records(&new)?.iter().any(|r| r.name == p.name) {
            new = added(&new, p)?;
        }
    }
    new = ordered(&new, wanted)?;
    if says_only(text, &new, known, wanted) {
        Ok(new)
    } else {
        Err(BY_HAND.into())
    }
}

/// The start of the line `at` is in.
fn line_start(text: &str, at: usize) -> usize {
    let before = text.get(..at).unwrap_or_default();
    before.rfind('\n').map_or(0, |i| i + 1)
}

fn without(text: &str, name: &str) -> Result<String, String> {
    let all = records(text)?;
    let Some(r) = all.iter().find(|r| r.name == name) else {
        return Ok(text.to_string());
    };
    if r.form != Form::Table {
        return edit::change_in(text, &[TABLE], name, None);
    }
    let whole = chunk(text, r)?;
    // the comment above it stays: it may be about more than this one
    let start = line_start(text, r.key.start);
    let mut new = text.to_string();
    // with the blank line that kept it from the next
    let rest = text.get(whole.end..).unwrap_or_default();
    let blank = rest.split_inclusive('\n').next();
    let blank = blank.filter(|l| l.trim().is_empty()).map_or(0, str::len);
    new.replace_range(start..whole.end + blank, "");
    Ok(new)
}

/// The records that are there, each with what is new about it.
fn changed(text: &str, wanted: &[Program]) -> Result<String, String> {
    let table: toml::Table = toml::from_str(text).map_err(|e| e.message().to_string())?;
    let now = entries(&table);
    let mut puts: Vec<(Range<usize>, String)> = Vec::new();
    for r in records(text)? {
        let Some(p) = wanted.iter().find(|p| p.was.as_ref() == Some(&r.name)) else {
            continue;
        };
        let Some(e) = now.iter().find(|e| e.name == r.name) else {
            continue;
        };
        if p.name != r.name {
            puts.push((r.key.clone(), key_text(&p.name)));
        }
        let (command, copy) = (p.argv != e.argv, p.copy != e.copy);
        let place = r.command.clone().unwrap_or(r.value.clone());
        let list = if command {
            p.list().to_string()
        } else {
            text.get(place.clone()).unwrap_or_default().to_string()
        };
        let word = word(p.copy).map(|w| w.to_string());
        match (r.form, copy) {
            (Form::List, true) => {
                let copy = word.unwrap_or_default();
                puts.push((r.value, format!("{{ command = {list}, copy = {copy} }}")));
                continue;
            }
            (Form::Line, true) if word.is_none() => {
                puts.push((r.value, list));
                continue;
            }
            _ => {}
        }
        if command {
            puts.push((place.clone(), list));
        }
        if !copy {
            continue;
        }
        puts.push(match (word, r.copy, r.form) {
            (Some(w), Some(at), _) => (at, w),
            (Some(w), None, Form::Table) => {
                let stop = if text.contains("\r\n") { "\r\n" } else { "\n" };
                (place.end..place.end, format!("{stop}copy = {w}"))
            }
            (Some(w), None, _) => (place.end..place.end, format!(", copy = {w}")),
            (None, Some(at), _) => (
                line_start(text, at.start)..line_end(text, at.end),
                String::new(),
            ),
            (None, None, _) => continue,
        });
    }
    puts.sort_by_key(|(at, _)| (at.start, at.end));
    let mut new = text.to_string();
    for (at, put) in puts.into_iter().rev() {
        new.replace_range(at, &put);
    }
    Ok(new)
}

/// One more at the end: as a table where the last one is a table, else on a line.
fn added(text: &str, p: &Program) -> Result<String, String> {
    let all = records(text)?;
    let Some(last) = all.iter().rfind(|r| r.form == Form::Table) else {
        return edit::change_in(text, &[TABLE], &p.name, Some(&p.value()));
    };
    let stop = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let at = chunk(text, last)?.end;
    let mut put = String::new();
    if !text.get(..at).is_some_and(|t| t.ends_with('\n')) {
        put.push_str(stop);
    }
    put.push_str(&format!("{stop}[{TABLE}.{}]{stop}", key_text(&p.name)));
    put.push_str(&format!("command = {}{stop}", p.list()));
    if let Some(copy) = word(p.copy) {
        put.push_str(&format!("copy = {copy}{stop}"));
    }
    let mut new = text.to_string();
    new.insert_str(at, &put);
    Ok(new)
}

/// Whether `line` is a comment of the user's own: no words of the template, no setting that sleeps.
fn is_note(line: &str) -> bool {
    let sleeps =
        |said: &str| said.starts_with('#') || said.starts_with('[') || said.contains(" = ");
    uncommented(line).is_some_and(|said| !sleeps(said))
}

/// Where the notes directly above `at`, the start of a line, begin.
fn above(text: &str, at: usize, is: fn(&str) -> bool) -> usize {
    let mut start = at;
    for line in text
        .get(..at)
        .unwrap_or_default()
        .split_inclusive('\n')
        .rev()
    {
        if !is(line) {
            break;
        }
        start -= line.len();
    }
    start
}

/// The lines of a record, whole, with the note above them.
fn chunk(text: &str, r: &Record) -> Result<Range<usize>, String> {
    let line = line_start(text, r.key.start);
    let start = above(text, line, is_note);
    if r.form != Form::Table {
        let alone = text
            .get(line..r.key.start)
            .is_some_and(|t| t.trim().is_empty());
        let end = line_end(text, r.value.end);
        return if alone {
            Ok(start..end)
        } else {
            Err(BY_HAND.into())
        };
    }
    let all = blocks(text);
    let block = all.iter().find(|b| b.head.contains(&r.key.start));
    let block = block.ok_or(BY_HAND)?;
    let next = block.lines.end;
    let end = if next == text.len() {
        next
    } else {
        above(text, next, |l| uncommented(l).is_some())
    };
    // the blank lines behind it belong to the place, not to the record
    let own = text.get(..end.max(block.head.end)).unwrap_or_default();
    Ok(start..line_end(text, own.trim_end().len()))
}

/// The records in the order of `wanted`: each takes the place of the one that stood there.
fn ordered(text: &str, wanted: &[Program]) -> Result<String, String> {
    let mut text = text.to_string();
    let all = records(&text)?;
    let names = |r: &&Record| wanted.iter().any(|p| p.name == r.name);
    let is: Vec<&str> = all.iter().filter(names).map(|r| r.name.as_str()).collect();
    let want: Vec<&str> = wanted.iter().map(|p| p.name.as_str()).collect();
    if is == want {
        return Ok(text);
    }
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let mut places = Vec::new();
    for r in all.iter().filter(names) {
        places.push((chunk(&text, r)?, r.form == Form::Table, r.name.as_str()));
    }
    places.sort_by_key(|(at, ..)| at.start);
    let mut puts = Vec::new();
    for ((at, table, _), name) in places.iter().zip(&want) {
        let from = places.iter().find(|(.., n)| n == name).ok_or(BY_HAND)?;
        // a line cannot stand behind a table: it would be the table's
        if from.1 != *table {
            return Err(BY_HAND.into());
        }
        puts.push((
            at.clone(),
            text.get(from.0.clone()).unwrap_or_default().to_string(),
        ));
    }
    let apart = places.windows(2).all(|w| w[0].0.end <= w[1].0.start);
    if !apart {
        return Err(BY_HAND.into());
    }
    let mut new = text.clone();
    for (at, put) in puts.into_iter().rev() {
        new.replace_range(at, &put);
    }
    Ok(new)
}

/// Whether `new` has the programs `wanted` in that order, and is `old` in all else.
fn says_only(old: &str, new: &str, known: &[String], wanted: &[Program]) -> bool {
    let read = |t: &str| toml::from_str::<toml::Table>(t).ok();
    let (Some(mut was), Some(mut is)) = (read(old), read(new)) else {
        return false;
    };
    let mut have = entries(&is);
    have.retain(|e| wanted.iter().any(|p| p.name == e.name));
    let same = have.len() == wanted.len() && wanted.iter().zip(&have).all(|(p, e)| p.is(e));
    // what the window does not know of is as it was, and so is every other table
    let others = |t: &mut toml::Table, ours: &dyn Fn(&str) -> bool| {
        let all = t.remove(TABLE);
        let mut rest = all.and_then(|v| v.as_table().cloned()).unwrap_or_default();
        rest.retain(|name, _| !ours(name));
        rest
    };
    let before = others(&mut was, &|n| known.iter().any(|k| k == n));
    let after = others(&mut is, &|n| wanted.iter().any(|p| p.name == n));
    same && before == after && was == is
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DEFAULT_CONFIG;

    fn of(text: &str) -> (Vec<String>, Vec<Program>) {
        let all = entries(&toml::from_str(text).unwrap());
        let names = all.iter().map(|e| e.name.clone()).collect();
        let to = |e: Entry| Program {
            was: Some(e.name.clone()),
            name: e.name,
            argv: e.argv,
            copy: e.copy,
        };
        (names, all.into_iter().map(to).collect())
    }

    fn program(name: &str, copy: EditCopy) -> Program {
        Program {
            was: None,
            name: name.into(),
            argv: vec![name.to_lowercase(), "{path}".into()],
            copy,
        }
    }

    /// Each step on what `text` has, and what is in the file then.
    fn after(text: &str, make: impl Fn(&mut Vec<Program>)) -> String {
        let (known, mut wanted) = of(text);
        make(&mut wanted);
        with(text, &known, &wanted).unwrap_or_else(|e| panic!("{e}\n{text}"))
    }

    const LINES: &str = "# mine\n[open_with]\n# paints\ngimp = { command = [\"gimp\", \"{path}\"], copy = true } # big\n\nink = [\n  \"inkscape\", # vectors\n  \"{path}\",\n]\n\"my own\" = [\"x\", \"{path}\"]\n\n[view]\nsort = \"size\"\n";
    const TABLES: &str = "[open_with.gimp]\ncommand = [\"gimp\", \"{path}\"] # big\ncopy = true\n\n# vectors\n[open_with.ink]\ncommand = [\"inkscape\", \"{path}\"]\n\n# how it looks\n[view]\nsort = \"size\"\n";

    #[test]
    fn a_program_goes_into_the_template_and_out_of_it() {
        for copy in [EditCopy::Off, EditCopy::Same, EditCopy::Png] {
            let one = after(DEFAULT_CONFIG, |w| w.push(program("GIMP", copy)));
            assert!(one.contains("\n[open_with]\nGIMP = "), "{copy:?}");
            let two = after(&one, |w| w.push(program("Photo Flare", EditCopy::Off)));
            assert!(two.contains("\n\"Photo Flare\" = [\"photo flare\", \"{path}\"]\n"));
            let swapped = after(&two, |w| w.swap(0, 1));
            assert_eq!(of(&swapped).0, ["Photo Flare", "GIMP"]);
            assert_eq!(after(&swapped, |w| w.swap(0, 1)), two);
            assert_eq!(after(&swapped, Vec::clear), DEFAULT_CONFIG);
        }
        let own = after("", |w| w.push(program("satty", EditCopy::Png)));
        assert_eq!(
            own,
            "[open_with]\nsatty = { command = [\"satty\", \"{path}\"], copy = \"png\" }\n"
        );
    }

    #[test]
    fn a_record_moves_as_a_whole_with_its_comment() {
        let moved = after(LINES, |w| w.swap(0, 1));
        assert_eq!(
            moved,
            "# mine\n[open_with]\nink = [\n  \"inkscape\", # vectors\n  \"{path}\",\n]\n\n# paints\ngimp = { command = [\"gimp\", \"{path}\"], copy = true } # big\n\"my own\" = [\"x\", \"{path}\"]\n\n[view]\nsort = \"size\"\n"
        );
        assert_eq!(after(&moved, |w| w.swap(0, 1)), LINES);
        let moved = after(TABLES, |w| w.swap(0, 1));
        assert_eq!(
            moved,
            "# vectors\n[open_with.ink]\ncommand = [\"inkscape\", \"{path}\"]\n\n[open_with.gimp]\ncommand = [\"gimp\", \"{path}\"] # big\ncopy = true\n\n# how it looks\n[view]\nsort = \"size\"\n"
        );
        assert_eq!(after(&moved, |w| w.swap(0, 1)), TABLES);
        // a file whose last line has no end
        let short = "[open_with]\na = [\"a\", \"{path}\"]\nb = [\"b\", \"{path}\"]";
        let moved = after(short, |w| w.reverse());
        assert_eq!(
            moved,
            "[open_with]\nb = [\"b\", \"{path}\"]\na = [\"a\", \"{path}\"]\n"
        );
    }

    #[test]
    fn only_what_is_new_about_a_record_changes() {
        for (text, copy, new) in [
            (
                LINES,
                EditCopy::Png,
                LINES.replace("copy = true", "copy = \"png\""),
            ),
            (
                LINES,
                EditCopy::Off,
                LINES.replace(
                    "{ command = [\"gimp\", \"{path}\"], copy = true }",
                    "[\"gimp\", \"{path}\"]",
                ),
            ),
            (
                TABLES,
                EditCopy::Png,
                TABLES.replace("copy = true", "copy = \"png\""),
            ),
            (TABLES, EditCopy::Off, TABLES.replace("copy = true\n", "")),
        ] {
            assert_eq!(after(text, |w| w[0].copy = copy), new);
        }
        // the second had none; its list keeps its lines and its words
        let two = after(LINES, |w| w[1].copy = EditCopy::Same);
        assert!(two.contains(
            "ink = { command = [\n  \"inkscape\", # vectors\n  \"{path}\",\n], copy = true }\n"
        ));
        let two = after(TABLES, |w| w[1].copy = EditCopy::Same);
        assert!(
            two.contains("[open_with.ink]\ncommand = [\"inkscape\", \"{path}\"]\ncopy = true\n\n#")
        );
        for text in [LINES, TABLES] {
            let new = after(text, |w| {
                w[0].name = "Paint it".into();
                w[0].argv = vec!["gimp".into(), "-n".into(), "{path}".into()];
            });
            let want = text.replacen("gimp", "\"Paint it\"", 1);
            assert_eq!(new, want.replace("[\"gimp\", ", "[\"gimp\", \"-n\", "));
            // two that change names
            let new = after(text, |w| {
                w[0].name = "ink".into();
                w[1].name = "gimp".into();
            });
            assert_eq!(of(&new).1[0].argv, ["gimp", "{path}"]);
            assert_eq!(after(text, |_| {}), text);
        }
        // a table that says no copy in words stays one
        let said = "[open_with]\na = { command = [\"a\", \"{path}\"], copy = false }\n";
        let new = after(said, |w| w[0].argv = vec!["b".into(), "{path}".into()]);
        assert_eq!(new, said.replace("\"a\"", "\"b\""));
    }

    #[test]
    fn a_program_goes_in_at_the_end_and_out_again_in_a_users_own_file() {
        for text in [LINES, TABLES] {
            let more = after(text, |w| w.push(program("krita", EditCopy::Same)));
            assert_eq!(of(&more).0.last().unwrap(), "krita");
            assert_eq!(after(&more, |w| drop(w.pop())), text, "{more}");
            // the first goes, its comment stays
            let less = after(text, |w| drop(w.remove(0)));
            assert_eq!(of(&less).0[0], "ink");
            assert_eq!(less.contains("# paints"), text == LINES);
        }
    }

    #[test]
    fn what_another_program_wrote_meanwhile_stays_and_what_cannot_be_done_is_said() {
        let (known, mut wanted) = of(LINES);
        wanted.swap(0, 1);
        wanted.pop();
        let now = LINES.replace("\n[view]", "new = [\"new\", \"{path}\"]\n\n[view]");
        let new = with(&now, &known, &wanted).unwrap();
        assert_eq!(of(&new).0, ["ink", "gimp", "new"]);
        // one the window had is gone: it comes back, for the user sees it
        let new = with("[view]\nsort = \"size\"\n", &known, &wanted).unwrap();
        assert_eq!(of(&new).0, ["ink", "gimp"]);
        // a line behind a table would be the table's own
        let mixed =
            "[open_with]\na = [\"a\", \"{path}\"]\n[open_with.b]\ncommand = [\"b\", \"{path}\"]\n";
        let (known, mut wanted) = of(mixed);
        wanted.swap(0, 1);
        assert_eq!(with(mixed, &known, &wanted), Err(BY_HAND.to_string()));
        let dotted = "[open_with]\na.command = [\"a\", \"{path}\"]\nb = [\"b\", \"{path}\"]\n";
        let (known, mut wanted) = of(dotted);
        wanted.swap(0, 1);
        assert_eq!(with(dotted, &known, &wanted), Err(BY_HAND.to_string()));
    }
}
