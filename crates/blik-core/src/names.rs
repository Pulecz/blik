//! What commands and settings were called before 0.8.7 (D-526, DESIGN sec 65). Who knows an old name still finds the thing by it, in
//! the command palette and in the search of the settings. The names of today, and whose words they are: docs/names.md.

use crate::input::Command;
use std::collections::HashMap;
use std::sync::LazyLock;

/// A line for each: its name in the config, a colon, the words it had. `setting` stands before a setting: `open_with` is both.
const BEFORE: &str = include_str!("before.txt");

/// What the command `id` was called before; nothing where that has not changed.
pub fn before_command(id: &str) -> &'static str {
    before(id)
}

/// The same for the setting `key`, its choices with it.
pub fn before_setting(key: &str) -> &'static str {
    before(&format!("setting {key}"))
}

/// `words` as a name that stands alone: "file size", "File size".
pub fn capital(words: &str) -> String {
    let mut rest = words.chars();
    let first = rest.next().map(|c| c.to_ascii_uppercase());
    first.into_iter().chain(rest).collect()
}

/// A line about a command as the window says it: "compare_swap: compare is closed" starts with the command's name there. The log keeps
/// the id.
pub fn said(line: &str) -> String {
    let named = line.split_once(": ").and_then(|(id, why)| {
        let name = id.parse::<Command>().ok()?.phrase();
        Some(format!("{}: {why}", name.trim_end_matches("...")))
    });
    named.unwrap_or_else(|| line.to_string())
}

fn before(id: &str) -> &'static str {
    static ALL: LazyLock<HashMap<&str, &str>> =
        LazyLock::new(|| BEFORE.lines().filter_map(|l| l.split_once(": ")).collect());
    ALL.get(id).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chrome::{items, Item, Menu};
    use crate::config::pages::{self, Control, PAGES};
    use std::collections::BTreeSet;

    /// The table people read, its lines cut into cells: the part under the heading `of`.
    fn table(of: &str) -> Vec<Vec<&'static str>> {
        let text = include_str!("../../../docs/names.md");
        let part = text.split("\n## ").find(|p| p.starts_with(of));
        let lines = part.unwrap_or_else(|| panic!("no part {of}")).lines();
        let cells = |l: &'static str| l.trim_matches('|').split('|').map(str::trim).collect();
        let rows = lines.filter(|l| l.starts_with("| ") && !l.contains("| Called so by |"));
        rows.map(cells).collect()
    }

    fn same(has: BTreeSet<Vec<String>>, table: BTreeSet<Vec<String>>) {
        let (more, less): (Vec<_>, Vec<_>) = (
            has.difference(&table).collect(),
            table.difference(&has).collect(),
        );
        assert!(
            more.is_empty() && less.is_empty(),
            "blik says, docs/names.md does not: {more:#?}\ndocs/names.md says, blik does not: {less:#?}"
        );
    }

    /// The first `n` cells of each line; the last cell, whose word it is, is never empty.
    fn first(rows: &[Vec<&str>], n: usize) -> BTreeSet<Vec<String>> {
        for r in rows {
            assert!(!r.last().unwrap().is_empty(), "whose word is it? {r:?}");
        }
        let cut = |r: &Vec<&str>| r[..n].iter().map(ToString::to_string).collect();
        rows.iter().map(cut).collect()
    }

    #[test]
    fn a_line_on_screen_starts_with_the_name_and_not_the_id() {
        for (line, shown) in [
            (
                "compare_swap: compare is closed",
                "Swap pictures: compare is closed",
            ),
            (
                "shrink_prompt: a: b",
                "Export resized copies, choose size: a: b",
            ),
            ("nothing to undo", "nothing to undo"),
            ("cannot open: a.jpg", "cannot open: a.jpg"),
        ] {
            assert_eq!(said(line), shown);
        }
    }

    #[test]
    fn every_command_has_its_name_from_the_table() {
        let of = |c: &Command| {
            let short = c.short().unwrap_or_default();
            let id = format!("`{}`", c.name());
            [id.as_str(), c.phrase(), short, before_command(c.name())]
                .map(String::from)
                .to_vec()
        };
        same(
            Command::all().iter().map(of).collect(),
            first(&table("Commands"), 4),
        );
    }

    #[test]
    fn every_setting_has_its_name_from_the_table() {
        let mut has = BTreeSet::new();
        let mut put = |id: String, name: &str| has.insert(vec![id, name.to_string()]);
        for page in PAGES {
            put(format!("page `{}`", page.id), page.name);
            for g in page.groups {
                put("group".into(), g.name);
            }
        }
        for row in pages::all().map(|p| p.row) {
            put(format!("`{}`", row.key), row.name);
            for (word, said) in row.control.choices() {
                let word = if word.is_empty() { "-" } else { *word };
                put(format!("`{} = {word}`", row.key), said);
            }
            let none = match row.control {
                Control::Text(none) | Control::Names(none) | Control::Command(none) => Some(none),
                Control::Number(n) => n.zero,
                _ => None,
            };
            if let Some(none) = none {
                put(format!("`{}` empty", row.key), none);
            }
        }
        // the ways to draw are named by the system: the table has those of all three
        let mut table = first(&table("Settings"), 2);
        table.retain(|r| has.contains(r) || !r[0].starts_with("`perf.renderer = "));
        same(has, table);
    }

    #[test]
    fn every_submenu_and_word_of_a_bar_has_its_line() {
        let all = Menu::ALL.into_iter().flat_map(items);
        let sub = |i: &Item| match i {
            Item::Cmd(Some(sub), _) => Some(vec![(*sub).to_string()]),
            _ => None,
        };
        let more = [crate::chrome::MOVE_TO, crate::chrome::COPY_TO];
        let more = more.map(|s| vec![s.to_string()]);
        same(
            all.filter_map(sub).chain(more).collect(),
            first(&table("Submenus"), 1),
        );
        let bar = Command::all().into_iter().filter_map(|c| c.bar_word());
        let bar = bar.map(|w| vec![w.to_string()]).collect();
        same(
            bar,
            first(&table("Buttons of the compare and the collage toolbar"), 1),
        );
    }

    /// An old name finds its command and its setting, and is one that is gone.
    #[test]
    fn what_a_thing_was_called_before_finds_it() {
        for l in BEFORE.lines() {
            let (id, old) = l.split_once(": ").unwrap_or_else(|| panic!("no line: {l}"));
            assert_eq!(before(id), old, "{id} has two lines");
            if let Some(key) = id.strip_prefix("setting ") {
                assert!(pages::find(old).any(|p| p.row.key == key), "{id}: {old}");
                continue;
            }
            let command = Command::all().into_iter().find(|c| c.name() == id);
            let command = command.unwrap_or_else(|| panic!("no command {id}"));
            let row = crate::palette::Row::new(command, String::new());
            assert!(crate::palette::matches(old, &row), "{id}: {old}");
            assert!(
                !old.split("; ").any(|o| o == command.phrase()),
                "{id}: {old}"
            );
        }
        assert_eq!(before("no_such_thing"), "");
        let program = pages::find("one more program").map(|p| p.row.key);
        assert_eq!(program.collect::<Vec<_>>(), ["open_with"]);
    }
}
