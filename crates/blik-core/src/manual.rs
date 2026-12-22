//! MANUAL.md held to the code (T-501): every setting is in its table with its default, every colour role is
//! named, and chapter 16 is the commands and default keys as they are. A command added or a key moved:
//! `BLIK_WRITE_MANUAL=1 cargo test -p blik-core manual` writes that chapter anew.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::config::{COLOR_KEYS, KNOWN_TABLES};
use crate::input::tests::every_command;
use crate::input::{Command, Keymap, Mode};
use crate::DEFAULT_CONFIG;

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../MANUAL.md");
const START: &str = "<!-- commands -->\n";
const END: &str = "<!-- /commands -->";

fn manual() -> String {
    std::fs::read_to_string(PATH).unwrap_or_else(|e| panic!("{PATH}: {e}"))
}

/// The defaults as the template writes them: `[table] key` to its value, a list on several lines as one.
fn defaults() -> BTreeMap<(String, String), String> {
    let mut out = BTreeMap::new();
    let mut table = String::new();
    let mut open: Option<(String, String)> = None;
    for line in DEFAULT_CONFIG.lines() {
        let Some(line) = line.strip_prefix("# ") else {
            continue;
        };
        let text = line.split("  #").next().unwrap_or(line).trim();
        if let Some((key, mut value)) = open.take() {
            let _ = write!(value, " {text}");
            if text.ends_with(']') {
                out.insert((table.clone(), key), value);
            } else {
                open = Some((key, value));
            }
        } else if let Some(name) = text.strip_prefix('[').and_then(|t| t.strip_suffix(']')) {
            table = name.to_string();
        } else if let Some((key, value)) = text.split_once(" = ") {
            if value.starts_with('[') && !value.ends_with(']') {
                open = Some((key.to_string(), value.to_string()));
            } else {
                out.insert((table.clone(), key.to_string()), value.to_string());
            }
        }
    }
    out
}

/// The rows of the settings table under `### [table]`: the key and its default as written there.
fn rows(text: &str, table: &str) -> Vec<(String, String)> {
    let Some((_, section)) = text.split_once(&format!("\n### [{table}]\n")) else {
        return Vec::new();
    };
    let section = section.split("\n#").next().unwrap_or(section);
    let cells = section.lines().filter_map(|l| l.strip_prefix("| `"));
    cells
        .filter_map(|l| {
            let (key, rest) = l.split_once("` | ")?;
            let (default, _) = rest.split_once(" | ")?;
            Some((key.to_string(), default.trim_matches('`').to_string()))
        })
        .collect()
}

#[test]
fn the_manual_has_every_setting_with_its_default() {
    let (text, defaults) = (manual(), defaults());
    let mut wrong = Vec::new();
    for (table, keys) in KNOWN_TABLES {
        let rows = rows(&text, table);
        for (key, _) in *keys {
            let want = defaults
                .get(&((*table).to_string(), (*key).to_string()))
                .map_or("unset", String::as_str);
            match rows.iter().find(|(k, _)| k == key) {
                None => wrong.push(format!("[{table}] {key} has no row")),
                Some((_, d)) if d != want => {
                    wrong.push(format!("[{table}] {key}: the manual says {d}, blik {want}"));
                }
                Some(_) => {}
            }
        }
        for (key, _) in &rows {
            if !keys.iter().any(|(k, _)| k == key) {
                wrong.push(format!("[{table}] {key} is no setting"));
            }
        }
    }
    for role in COLOR_KEYS {
        if !text.contains(&format!("\n| `{role}` | ")) {
            wrong.push(format!("[colors] {role} has no row"));
        }
    }
    assert!(wrong.is_empty(), "MANUAL.md:\n{}", wrong.join("\n"));
}

/// Chapter 16's tables: a table a group, a row a command, its default keys, the viewer's without a word.
fn commands() -> String {
    let keymap = Keymap::defaults();
    let sets = [
        (Mode::Viewer, ""),
        (Mode::Grid, "grid"),
        (Mode::Tree, "tree"),
        (Mode::Compare, "compare"),
        (Mode::Collage, "collage"),
        (Mode::Video, "video"),
        (Mode::Tiles, "tiles"),
    ];
    let viewer = keymap.bindings(Mode::Viewer);
    let keys = |cmd: Command| {
        let mut out: Vec<String> = Vec::new();
        for (mode, word) in sets {
            let own: Vec<String> = keymap
                .bindings(mode)
                .into_iter()
                .filter(|b| b.1 == cmd && (mode == Mode::Viewer || !viewer.contains(b)))
                .map(|(chord, _)| format!("`{chord}`"))
                .collect();
            if !own.is_empty() {
                let space = if word.is_empty() { "" } else { ": " };
                out.push(format!("{word}{space}{}", own.join(" ")));
            }
        }
        out.join("; ")
    };
    let mut groups: Vec<(&str, Vec<Command>)> = Vec::new();
    let mut all = every_command();
    let rank = |c: &Command| Command::GROUPS.iter().position(|g| *g == c.group());
    all.sort_by_key(rank);
    for c in all {
        match groups.last_mut() {
            Some((g, list)) if *g == c.group() => list.push(c),
            _ => groups.push((c.group(), vec![c])),
        }
    }
    let mut out = String::new();
    for (group, list) in groups {
        let _ = write!(
            out,
            "\n### {group}\n| command | what it does | keys |\n|---|---|---|\n"
        );
        for c in list {
            let _ = writeln!(out, "| `{}` | {} | {} |", c.name(), c.phrase(), keys(c));
        }
    }
    out.push('\n');
    out
}

#[test]
fn the_manual_has_every_command_with_its_keys() {
    let (text, want) = (manual(), commands());
    let (head, rest) = text.split_once(START).expect("the commands' first mark");
    let (now, tail) = rest.split_once(END).expect("the commands' last mark");
    if std::env::var_os("BLIK_WRITE_MANUAL").is_some() {
        std::fs::write(PATH, format!("{head}{START}{want}{END}{tail}")).expect("MANUAL.md");
        return;
    }
    let gone: Vec<&str> = want.lines().filter(|l| !now.contains(l)).collect();
    assert!(
        now == want,
        "MANUAL.md, chapter 16 is not what blik has (BLIK_WRITE_MANUAL=1 cargo test -p blik-core manual):\n{}",
        gone.join("\n")
    );
}

#[test]
fn the_manual_names_every_word_of_the_filter() {
    let text = manual();
    for w in crate::query::WORDS {
        let (first, more) = (format!("| `{}:", w.key), format!(", `{}:", w.key));
        assert!(
            text.contains(&first) || text.contains(&more),
            "{}: is not in the filter's table of MANUAL.md, chapter 8",
            w.key
        );
    }
}
