//! Every key the config may hold and the kind of its value ([`KNOWN_TABLES`]). A key that is not here, or a value of the
//! wrong kind, stops the start and names its line (D-340).

use super::theme::COLOR_KEYS;

/// The settings tables blik knows and their keys, for the unknown-key warnings. `[targets]` (slots 1..9)
/// and `[keys.<mode>]` validate their own entries.
/// The TOML kind a known key takes (T-355, D-340, standard rule 32): another kind stops the start.
/// A value of the right kind that blik cannot use (a bad name, a number out of range) warns and keeps
/// the default, as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Bool,
    Int,
    /// A whole number or one with a point.
    Num,
    Str,
    /// A list of strings.
    StrList,
}

impl Kind {
    pub(crate) fn holds(self, v: &toml::Value) -> bool {
        match self {
            Kind::Bool => v.is_bool(),
            Kind::Int => v.is_integer(),
            Kind::Num => v.is_integer() || v.is_float(),
            Kind::Str => v.is_str(),
            Kind::StrList => v
                .as_array()
                .is_some_and(|a| a.iter().all(toml::Value::is_str)),
        }
    }

    pub(crate) fn words(self) -> &'static str {
        match self {
            Kind::Bool => "true or false",
            Kind::Int => "a whole number",
            Kind::Num => "a number",
            Kind::Str => "a string in quotes",
            Kind::StrList => "a list of strings in quotes",
        }
    }
}

/// What a TOML value is, in the error's words.
pub(crate) fn kind_of(v: &toml::Value) -> &'static str {
    match v {
        toml::Value::String(_) => "a string",
        toml::Value::Integer(_) => "a whole number",
        toml::Value::Float(_) => "a number with a point",
        toml::Value::Boolean(_) => "true / false",
        toml::Value::Datetime(_) => "a date",
        toml::Value::Array(_) => "a list",
        toml::Value::Table(_) => "a table",
    }
}

/// Keys an older blik read and this one does not: (table, key or "*" for the whole table, the
/// version that stopped reading it, what is there instead). A config that holds one warns and starts
/// (D-340: an upgrade never stops a working config). A key that leaves [`KNOWN_TABLES`] comes here;
/// the frozen list in the tests fails when one just goes.
pub(crate) const RETIRED: &[(&str, &str, &str, &str)] = &[(
    "video",
    "tile_ui",
    "0.6.147",
    "a video tile's controls are blik's own strip (T-477, D-396)",
)];

/// The key sets of `[keys.NAME]`.
const KEY_SETS: [&str; 7] = [
    "viewer", "grid", "tree", "compare", "collage", "video", "tiles",
];

/// Every table blik reads and each of its keys with the kind it takes (T-355). `[colors]` is
/// [`COLOR_KEYS`], every one a string; `[keys.NAME]`, `[targets]` and `[open_with]` hold the user's
/// own names and are checked apart.
pub(crate) const KNOWN_TABLES: &[(&str, &[(&str, Kind)])] = &[
    (
        "view",
        &[
            ("sort", Kind::Str),
            ("sort_reverse", Kind::Bool),
            ("recursive", Kind::Bool),
            ("open_folder_recursive", Kind::Bool),
            ("slideshow_secs", Kind::Num),
            ("slideshow_loop", Kind::Bool),
            ("slideshow_order", Kind::Str),
            ("slideshow_transition", Kind::Str),
            ("slideshow_fade_ms", Kind::Int),
            ("slideshow_step", Kind::Num),
            ("slideshow_scroll", Kind::Str),
            ("slideshow_scroll_secs", Kind::Num),
            ("slideshow_progress", Kind::Str),
            ("slideshow_progress_px", Kind::Int),
            ("slideshow_progress_color", Kind::Str),
            ("slideshow_hover_pause", Kind::Bool),
            ("transparency", Kind::Str),
            ("fullscreen_fit", Kind::Str),
            ("strip_detect", Kind::Bool),
            ("key_answers", Kind::Bool),
            ("colour_management", Kind::Bool),
            ("wide_colour", Kind::Str),
            ("hdr", Kind::Str),
            ("picture_strip", Kind::Bool),
            ("strip_height", Kind::Int),
            ("strip_neighbour_preview", Kind::Bool),
            ("loupe", Kind::Str),
            ("list_end", Kind::Str),
            ("remember", Kind::Str),
        ],
    ),
    (
        "cull",
        &[
            ("arm_on_start", Kind::Bool),
            ("companions", Kind::Bool),
            ("companion_exts", Kind::StrList),
            ("group_gap_s", Kind::Int),
        ],
    ),
    (
        "perf",
        &[
            ("thumb_workers", Kind::Int),
            ("cache_mb", Kind::Int),
            ("decode_max_mb", Kind::Int),
            ("gpu", Kind::Bool),
            ("renderer", Kind::Str),
            ("thumb_cache", Kind::Bool),
        ],
    ),
    (
        "info",
        &[
            ("fields", Kind::StrList),
            ("video_fields", Kind::StrList),
            ("full_fields", Kind::StrList),
            ("shows", Kind::Str),
        ],
    ),
    ("mouse", &[("click_navigates", Kind::Bool)]),
    (
        "tree",
        &[
            ("counts", Kind::Bool),
            ("show_hidden", Kind::Bool),
            ("width", Kind::Int),
            ("open_on_start", Kind::Bool),
            ("recent", Kind::Int),
            ("start", Kind::Str),
            ("count_below", Kind::Bool),
        ],
    ),
    (
        "session",
        &[("resume", Kind::Bool), ("remember", Kind::Int)],
    ),
    ("files", &[("watch", Kind::Bool)]),
    ("log", &[("events", Kind::Bool)]),
    (
        "advanced",
        &[
            ("open_folder_limit", Kind::Int),
            ("jpeg_scaled_first_paint", Kind::Bool),
        ],
    ),
    (
        "edit",
        &[
            ("rotate_keeps_mtime", Kind::Bool),
            ("jpeg_lossy_fallback", Kind::Bool),
            ("jpeg_fallback_quality", Kind::Int),
            ("crop_aspect_ratios", Kind::StrList),
            ("crop_thirds", Kind::Bool),
            ("undo", Kind::Str),
            ("undo_memory_mb", Kind::Int),
        ],
    ),
    ("undo", &[("depth", Kind::Int)]),
    (
        "ui",
        &[
            ("chrome", Kind::Str),
            ("picker_path_line", Kind::Bool),
            ("theme", Kind::Str),
        ],
    ),
    (
        "plugins",
        &[
            ("http", Kind::Bool),
            ("ipc", Kind::Bool),
            ("wasm", Kind::Bool),
            ("histogram", Kind::Bool),
            ("shake", Kind::Bool),
            ("tilt", Kind::Bool),
            ("phone", Kind::Bool),
            ("genre", Kind::Bool),
            ("colours", Kind::Bool),
            ("screenshot", Kind::Bool),
            ("xmp", Kind::Bool),
            ("lut", Kind::Bool),
            ("peaking", Kind::Bool),
            ("assess", Kind::Bool),
            ("brisque", Kind::Bool),
            ("video", Kind::Bool),
        ],
    ),
    (
        "video",
        &[
            ("at_end", Kind::Str),
            ("single_ui", Kind::Str),
            ("progress", Kind::Str),
            ("hint", Kind::Str),
            ("tiles", Kind::Int),
            ("tiles_layout", Kind::Str),
            ("tile_sound", Kind::Str),
            ("tile_focus", Kind::Str),
            ("tile_fill", Kind::Str),
            ("tile_outline_secs", Kind::Num),
            ("tiles_bar", Kind::Str),
            ("tiles_close_all_confirm", Kind::Bool),
            ("tiles_bar_hide_secs", Kind::Num),
            ("clip_framedrop", Kind::Str),
            ("clip_back_frames_mib", Kind::Int),
        ],
    ),
    (
        "grid",
        &[
            ("video_slideshow", Kind::Str),
            ("cell", Kind::Int),
            ("stars", Kind::Bool),
            ("shape", Kind::Str),
            ("names", Kind::Bool),
            ("name_format", Kind::Str),
            ("line", Kind::Bool),
            ("bursts", Kind::Str),
            ("burst_gap_s", Kind::Int),
        ],
    ),
    ("ipc", &[("server", Kind::Str)]),
    ("http", &[("max_mb", Kind::Int)]),
    (
        "links",
        &[("folders", Kind::StrList), ("program", Kind::StrList)],
    ),
    (
        "clipboard",
        &[
            ("image_command", Kind::StrList),
            ("text_command", Kind::StrList),
        ],
    ),
    (
        "organize",
        &[("rename_pattern", Kind::Str), ("folder_pattern", Kind::Str)],
    ),
    (
        "batch",
        &[
            ("shrink_size", Kind::Int),
            ("jpeg_quality", Kind::Int),
            ("avif_quality", Kind::Int),
            ("webp_quality", Kind::Int),
            ("avif_speed", Kind::Int),
            ("jobs", Kind::Int),
            ("metadata", Kind::Str),
            ("export_dir", Kind::Str),
        ],
    ),
    (
        "sheet",
        &[
            ("theme", Kind::Str),
            ("background", Kind::Str),
            ("ink", Kind::Str),
        ],
    ),
    (
        "collage",
        &[
            ("count", Kind::Int),
            ("layouts", Kind::StrList),
            ("slideshow", Kind::Str),
        ],
    ),
];

/// Warn about tables and keys blik does not know (a typo like `[perf] thumb_wokers` must not be silent).
/// Rule 32's check of a parsed config (T-355, D-340): the errors (an unknown table or key, a value of
/// the wrong kind, a bad `[keys.NAME]` / `[targets]` / `[open_with]` entry), each with the file, the
/// line and the key, and the warnings for keys an older blik read (`retired`).
pub(crate) fn strict_check(
    text: &str,
    table: &toml::Table,
    label: &str,
    retired: &[(&str, &str, &str, &str)],
) -> (Vec<String>, Vec<String>) {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let at = |path: &str, key: Option<&str>| match line_in(text, path, key) {
        Some(n) => format!("config: {label}:{n}:"),
        None => format!("config: {label}:"),
    };
    let retired_since = |t: &str, k: &str| {
        retired
            .iter()
            .find(|(rt, rk, ..)| *rt == t && (*rk == k || *rk == "*"))
            .map(|(_, _, since, now)| {
                let now = if now.is_empty() {
                    String::new()
                } else {
                    format!(": {now}")
                };
                format!("is no longer read (since blik {since}), ignored{now}")
            })
    };
    for (name, value) in table {
        let Some(sect) = value.as_table() else {
            match retired_since("", name) {
                Some(v) => warnings.push(format!("{} {name} {v}", at("", Some(name)))),
                None => errors.push(format!(
                    "{} {name} is not a blik setting (settings sit under a [table])",
                    at("", Some(name))
                )),
            }
            continue;
        };
        match name.as_str() {
            "keys" => check_keys(sect, &at, &mut errors),
            "targets" => {
                for (slot, v) in sect {
                    if !matches!(slot.parse::<u8>(), Ok(1..=9)) {
                        errors.push(format!(
                            "{} [targets] {slot} is not a slot (1 .. 9)",
                            at("targets", Some(slot))
                        ));
                    } else if !v.is_str() {
                        errors.push(format!(
                            "{} [targets] {slot} must be a folder path in quotes, not {}",
                            at("targets", Some(slot)),
                            kind_of(v)
                        ));
                    }
                }
            }
            "open_with" => check_open_with(sect, &at, &mut errors),
            _ => {
                let known: Option<Vec<(&str, Kind)>> = if name == "colors" {
                    Some(COLOR_KEYS.iter().map(|k| (*k, Kind::Str)).collect())
                } else {
                    KNOWN_TABLES
                        .iter()
                        .find(|(t, _)| t == name)
                        .map(|(_, keys)| keys.to_vec())
                };
                let Some(known) = known else {
                    match retired_since(name, "*") {
                        Some(v) => warnings.push(format!("{} [{name}] {v}", at(name, None))),
                        None => {
                            errors.push(format!("{} [{name}] is not a blik table", at(name, None)))
                        }
                    }
                    continue;
                };
                for (key, v) in sect {
                    match known.iter().find(|(k, _)| k == key) {
                        Some((_, kind)) if kind.holds(v) => {}
                        Some((_, kind)) => errors.push(format!(
                            "{} [{name}] {key} must be {}, not {}",
                            at(name, Some(key)),
                            kind.words(),
                            kind_of(v)
                        )),
                        None => match retired_since(name, key) {
                            Some(v) => {
                                warnings.push(format!("{} [{name}] {key} {v}", at(name, Some(key))))
                            }
                            None => errors.push(format!(
                                "{} [{name}] {key} is not a blik setting",
                                at(name, Some(key))
                            )),
                        },
                    }
                }
            }
        }
    }
    (errors, warnings)
}

/// `[keys.NAME]`: a known key set each, every binding a command name in quotes. A chord or a command
/// blik does not know stays a warning ([`apply_keys`]): the chords are the user's own names.
fn check_keys(
    keys: &toml::Table,
    at: &dyn Fn(&str, Option<&str>) -> String,
    errors: &mut Vec<String>,
) {
    for (set, v) in keys {
        let path = format!("keys.{set}");
        let Some(binds) = v.as_table() else {
            errors.push(format!(
                "{} [keys] {set} must be a [keys.{set}] table, not {}",
                at("keys", Some(set)),
                kind_of(v)
            ));
            continue;
        };
        if !KEY_SETS.contains(&set.as_str()) {
            errors.push(format!(
                "{} [keys.{set}] is not a key set ({})",
                at(&path, None),
                KEY_SETS.join(", ")
            ));
            continue;
        }
        for (chord, cmd) in binds {
            if !cmd.is_str() {
                errors.push(format!(
                    "{} [keys.{set}] {chord} must be a command name in quotes, not {}",
                    at(&path, Some(chord)),
                    kind_of(cmd)
                ));
            }
        }
    }
}

/// `[open_with]`: each record `NAME = ["program", ...]` or a table (`[open_with.NAME]` or inline)
/// holding `command` (a list of strings) and `copy` (true or false).
fn check_open_with(
    records: &toml::Table,
    at: &dyn Fn(&str, Option<&str>) -> String,
    errors: &mut Vec<String>,
) {
    for (name, v) in records {
        // the key's own line in an `[open_with.NAME]` block, else that header's, else the
        // `NAME = ...` line under `[open_with]`
        let path = format!("open_with.{name}");
        let here_key = |key: Option<&str>| {
            let none = at("\0", None);
            [at(&path, key), at(&path, None), at("open_with", Some(name))]
                .into_iter()
                .find(|c| *c != none)
                .unwrap_or(none)
        };
        let here = || here_key(None);
        match v {
            toml::Value::Array(_) if Kind::StrList.holds(v) => {}
            toml::Value::Table(t) => {
                for (key, kv) in t {
                    // T-356 (D-354): copy is true, false or "png"; another string stops the start
                    // (falling back to the file itself would let an annotator write over it)
                    if key == "copy" {
                        if !(kv.is_bool() || kv.as_str() == Some("png")) {
                            errors.push(format!(
                                "{} [open_with.{name}] copy must be true, false or \"png\", not {}",
                                here_key(Some(key)),
                                kv.as_str().map_or_else(|| kind_of(kv).to_string(), |s| format!("\"{s}\""))
                            ));
                        }
                        continue;
                    }
                    let want = match key.as_str() {
                        "command" => Kind::StrList,
                        _ => {
                            errors.push(format!(
                                "{} [open_with.{name}] {key} is not a blik setting (command, copy)",
                                here_key(Some(key))
                            ));
                            continue;
                        }
                    };
                    if !want.holds(kv) {
                        errors.push(format!(
                            "{} [open_with.{name}] {key} must be {}, not {}",
                            here_key(Some(key)),
                            want.words(),
                            kind_of(kv)
                        ));
                    }
                }
            }
            _ => errors.push(format!(
                "{} [open_with] {name} must be [\"program\", \"{{path}}\"] or an [open_with.{name}] \
                 table, not {}",
                here(),
                kind_of(v)
            )),
        }
    }
}

/// The 1-based line of `key` under the header `[path]` ("" = before any header), or of the header
/// itself when `key` is None. blik's own plain form only: a key written dotted or inside an inline
/// table is not found, and its message then names no line.
fn line_in(text: &str, path: &str, key: Option<&str>) -> Option<usize> {
    let mut cur = String::new();
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim();
        if let Some(h) = l.strip_prefix('[') {
            let name: String = h
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or("")
                .chars()
                .filter(|c| !matches!(c, '"' | '\'' | ' '))
                .collect();
            if key.is_none() && name == path {
                return Some(i + 1);
            }
            cur = name;
            continue;
        }
        if let Some(k) = key {
            if cur == path && key_of(l) == Some(k) {
                return Some(i + 1);
            }
        }
    }
    None
}

/// The key a `key = value` line sets (quotes taken off), or None.
fn key_of(line: &str) -> Option<&str> {
    for q in ['"', '\''] {
        if let Some(rest) = line.strip_prefix(q) {
            let (k, after) = rest.split_once(q)?;
            return after.trim_start().starts_with('=').then_some(k);
        }
    }
    let (k, _) = line.split_once('=')?;
    let k = k.trim();
    (!k.is_empty() && !k.starts_with('#')).then_some(k)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::read::parse;
    use crate::config::settings::{LoadedConfig, Renderer};
    use crate::config::tests::{all_on, table};
    use crate::input::Keymap;
    use crate::scan::SortKey;
    use crate::DEFAULT_CONFIG;

    #[test]
    fn an_unknown_key_or_table_stops_the_start_with_its_line() {
        let text =
            "zoom = 2\n[view]\nslideshow_sec = 2\nsort = \"size\"\n[perff]\nthumb_workers = 3\n";
        let cfg = parse(text, "t");
        assert_eq!(
            cfg.errors,
            vec![
                "config: t:1: zoom is not a blik setting (settings sit under a [table])",
                "config: t:3: [view] slideshow_sec is not a blik setting",
                "config: t:5: [perff] is not a blik table",
            ]
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let report = cfg.stop_report().expect("errors stop the start");
        assert!(
            report.contains("3 error(s)") && report.contains("--config /dev/null"),
            "{report}"
        );
        assert!(parse("[view]\nsort = \"size\"\n", "t")
            .stop_report()
            .is_none());
    }

    #[test]
    fn a_syntax_error_or_a_duplicate_key_stops_the_start_with_its_line() {
        let cfg = parse("[view]\n\n[perf\nsort = \"mtime\"\n", "t");
        assert_eq!(cfg.errors.len(), 1, "{:?}", cfg.errors);
        assert!(
            cfg.errors[0].starts_with("config: t:3: "),
            "{:?}",
            cfg.errors
        );
        assert_eq!(
            cfg.sort,
            SortKey::Natural,
            "nothing from a broken file applies"
        );
        assert_eq!(cfg.keymap, Keymap::defaults());
        let dup = parse(
            "[view]\nsort = \"size\"\nrecursive = true\nsort = \"mtime\"\n",
            "t",
        );
        assert_eq!(dup.errors.len(), 1, "{:?}", dup.errors);
        assert!(
            dup.errors[0].starts_with("config: t:4: ")
                && dup.errors[0].contains("duplicate key")
                && dup.errors[0].contains("sort"),
            "{:?}",
            dup.errors
        );
        let twice = parse("[view]\nsort = \"size\"\n[view]\nrecursive = true\n", "t");
        assert!(
            twice.errors.len() == 1 && twice.errors[0].starts_with("config: t:3: "),
            "{:?}",
            twice.errors
        );
    }

    #[test]
    fn a_value_of_the_wrong_kind_stops_the_start_with_its_line() {
        let text = "[view]\nrecursive = \"yes\"\nslideshow_secs = 2.5\n\
                    [keys.viewer]\nl = 3\n\
                    [targets]\n1 = 5\n12 = \"~/x\"\n\
                    [open_with]\ngimp = \"gimp\"\n\
                    [open_with.krita]\ncommand = \"krita\"\nkopy = true\n\
                    [keys.viewr]\nl = \"next\"\n";
        let cfg = parse(text, "t");
        assert_eq!(
            cfg.errors,
            vec![
                "config: t:2: [view] recursive must be true or false, not a string",
                "config: t:5: [keys.viewer] l must be a command name in quotes, not a whole number",
                "config: t:14: [keys.viewr] is not a key set (viewer, grid, tree, compare, collage, \
                 video, tiles)",
                "config: t:7: [targets] 1 must be a folder path in quotes, not a whole number",
                "config: t:8: [targets] 12 is not a slot (1 .. 9)",
                "config: t:10: [open_with] gimp must be [\"program\", \"{path}\"] or an \
                 [open_with.gimp] table, not a string",
                "config: t:12: [open_with.krita] command must be a list of strings in quotes, not \
                 a string",
                "config: t:13: [open_with.krita] kopy is not a blik setting (command, copy)",
            ]
        );
        // a number with a point where a whole one or a point is fine; the right kind, a bad value:
        // a warning, as before
        let ok = parse("[view]\nslideshow_secs = 2.5\nsort = \"sizes\"\n", "t");
        assert!(ok.errors.is_empty(), "{:?}", ok.errors);
        assert_eq!(ok.warnings.len(), 1, "{:?}", ok.warnings);
    }

    #[test]
    fn open_with_copy_takes_true_false_or_png_and_stops_on_another_string() {
        let ok = parse(
            "[open_with.satty]\ncommand = [\"satty\", \"{path}\"]\ncopy = \"png\"\n\
             [open_with.gimp]\ncommand = [\"gimp\", \"{path}\"]\ncopy = true\n",
            "t",
        );
        assert!(ok.errors.is_empty(), "{:?}", ok.errors);
        assert_eq!(
            ok.open_with.iter().map(|e| e.copy).collect::<Vec<_>>(),
            [
                crate::open_with::EditCopy::Png,
                crate::open_with::EditCopy::Same
            ]
        );
        let bad = parse(
            "[open_with.satty]\ncommand = [\"satty\", \"{path}\"]\ncopy = \"jpg\"\n\
             [open_with.x]\ncommand = [\"x\", \"{path}\"]\ncopy = 2\n",
            "t",
        );
        assert_eq!(
            bad.errors,
            vec![
                "config: t:3: [open_with.satty] copy must be true, false or \"png\", not \"jpg\"",
                "config: t:6: [open_with.x] copy must be true, false or \"png\", not a whole number",
            ]
        );
    }

    #[test]
    fn a_key_an_older_blik_read_warns_and_starts() {
        let text = "zoom = 2\n[view]\nslideshow_sec = 2\n[old]\nx = 1\n";
        let retired = [
            ("", "zoom", "0.6.200", ""),
            ("view", "slideshow_sec", "0.6.201", "it is slideshow_secs"),
            ("old", "*", "0.6.202", ""),
        ];
        let (errors, warnings) = strict_check(text, &table(text), "t", &retired);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(
            warnings,
            vec![
                "config: t:1: zoom is no longer read (since blik 0.6.200), ignored",
                "config: t:3: [view] slideshow_sec is no longer read (since blik 0.6.201), ignored: it is slideshow_secs",
                "config: t:4: [old] is no longer read (since blik 0.6.202), ignored",
            ]
        );
    }

    #[test]
    fn every_setting_turned_on_gives_exactly_the_defaults() {
        // rule 32: `##` explains, `# ` is a setting at its default, said in the first lines; no line
        // is live and no prose is a single `#`
        let head: String = DEFAULT_CONFIG
            .lines()
            .take(12)
            .collect::<Vec<_>>()
            .join("\n");
        assert!(head.contains("`##`") && head.contains("`# `"), "{head}");
        for (i, l) in DEFAULT_CONFIG.lines().enumerate() {
            assert!(
                l.is_empty() || l.starts_with("##") || l.starts_with("# "),
                "line {}: {l}",
                i + 1
            );
        }
        let text = all_on(DEFAULT_CONFIG);
        let mut on = parse(&text, "all-on");
        assert!(on.errors.is_empty(), "{:?}", on.errors);
        assert!(on.warnings.is_empty(), "{:?}", on.warnings);
        // the colours the template names are the dark theme's own, so nothing is over the theme; the
        // renderer it names is the package's (glow, D-179), the built-in None = the build's own
        on.colors_over.clear();
        if on.perf_renderer == Some(Renderer::Glow) {
            on.perf_renderer = None;
        }
        // the sheet's theme unset is dark (D-102)
        if on.sheet.theme.as_deref() == Some("dark") {
            on.sheet.theme = None;
        }
        // the template names every setting; unset, a blik with mpv scripts says they do not run (T-504)
        assert!(std::mem::take(&mut on.video_single_ui_named));
        // and the view: unset, it is the one picked last (D-509)
        assert_eq!(on.grid_view.take(), Some(Default::default()));
        // the template names Linux's programs
        if cfg!(target_os = "macos") {
            let ours = LoadedConfig::builtin();
            on.clipboard_image = ours.clipboard_image;
            on.clipboard_text = ours.clipboard_text;
        }
        // the keymap's maps print in no fixed order: compared as maps, the rest field by field
        let builtin = LoadedConfig::builtin();
        assert_eq!(on.keymap, builtin.keymap);
        on.keymap = builtin.keymap.clone();
        let (got, want) = (format!("{on:?}"), format!("{builtin:?}"));
        let at = got
            .bytes()
            .zip(want.bytes())
            .position(|(a, b)| a != b)
            .unwrap_or(got.len().min(want.len()));
        let near = |s: &str| {
            s.get(at.saturating_sub(120)..(at + 120).min(s.len()))
                .unwrap_or("")
                .to_string()
        };
        assert!(
            got == want,
            "all on: ...{}...\nbuilt-in: ...{}...",
            near(&got),
            near(&want)
        );
        // every key blik reads is in the template, of the kind it takes; the three with no literal
        // default (unset = the accent colour, the sheet theme's own) are told in prose
        let no_literal = [
            ("view", "slideshow_progress_color"),
            ("sheet", "background"),
            ("sheet", "ink"),
        ];
        let t = table(&text);
        for (name, keys) in KNOWN_TABLES {
            for (key, kind) in *keys {
                if no_literal.contains(&(*name, *key)) {
                    continue;
                }
                let v = t.get(*name).and_then(|s| s.get(*key));
                assert!(
                    v.is_some_and(|v| kind.holds(v)),
                    "[{name}] {key}: {v:?} in the template, {kind:?} wanted"
                );
            }
        }
        for key in COLOR_KEYS {
            assert!(
                t.get("colors").and_then(|s| s.get(key)).is_some(),
                "[colors] {key}"
            );
        }
    }

    /// Every key blik has read (as of 0.6.118), table.key. A key never just leaves blik: it goes to
    /// [`RETIRED`] with the version, so an older config still starts (D-340). A new key is added here.
    const EVER_KNOWN: &str =
        "view.sort view.sort_reverse view.recursive view.open_folder_recursive \
         view.slideshow_secs view.slideshow_loop view.slideshow_order \
         view.slideshow_transition view.slideshow_fade_ms view.slideshow_step \
         view.slideshow_progress view.slideshow_progress_px view.slideshow_progress_color \
         view.slideshow_hover_pause view.transparency view.fullscreen_fit view.strip_detect view.key_answers \
         view.slideshow_scroll view.slideshow_scroll_secs \
         view.colour_management view.wide_colour view.hdr view.picture_strip view.strip_height view.strip_neighbour_preview view.loupe view.list_end view.remember cull.arm_on_start cull.companions \
         cull.companion_exts cull.group_gap_s perf.thumb_workers perf.cache_mb \
         perf.decode_max_mb perf.gpu perf.renderer perf.thumb_cache info.fields \
         info.video_fields info.full_fields info.shows mouse.click_navigates tree.counts \
         tree.show_hidden tree.width tree.open_on_start tree.recent tree.start tree.count_below session.resume \
         session.remember files.watch log.events advanced.open_folder_limit \
         advanced.jpeg_scaled_first_paint edit.rotate_keeps_mtime edit.jpeg_lossy_fallback \
         edit.jpeg_fallback_quality edit.crop_aspect_ratios edit.crop_thirds edit.undo edit.undo_memory_mb \
         undo.depth ui.chrome ui.picker_path_line ui.theme plugins.http plugins.ipc \
         plugins.wasm plugins.histogram plugins.shake plugins.tilt plugins.phone \
         plugins.genre plugins.colours plugins.screenshot plugins.xmp plugins.lut \
         plugins.peaking plugins.assess plugins.brisque plugins.video video.at_end \
         video.single_ui video.progress video.hint video.tiles video.tiles_layout video.tile_sound video.tile_focus \
         video.tile_fill video.tile_outline_secs video.tiles_bar video.tiles_close_all_confirm \
         video.tiles_bar_hide_secs video.tile_ui \
         video.clip_framedrop \
         video.clip_back_frames_mib grid.video_slideshow grid.cell grid.shape grid.names grid.name_format grid.line grid.bursts grid.burst_gap_s \
         grid.stars ipc.server \
         http.max_mb links.folders links.program clipboard.image_command clipboard.text_command organize.rename_pattern \
         organize.folder_pattern batch.shrink_size batch.jpeg_quality batch.avif_quality \
         batch.webp_quality batch.avif_speed batch.jobs batch.metadata batch.export_dir \
         sheet.theme sheet.background sheet.ink collage.count collage.layouts \
         collage.slideshow colors.background colors.grid_background colors.panel_background \
         colors.accent colors.mark colors.alert colors.text colors.dim_text \
         colors.faint_text colors.ok colors.armed colors.tree_other_fs \
         colors.tree_unreadable colors.tree_gone colors.tree_cursor_idle";

    #[test]
    fn a_key_blik_read_once_is_read_or_retired_never_unknown() {
        let live: Vec<String> = KNOWN_TABLES
            .iter()
            .flat_map(|(t, keys)| keys.iter().map(move |(k, _)| format!("{t}.{k}")))
            .chain(COLOR_KEYS.iter().map(|k| format!("colors.{k}")))
            .collect();
        let ever: Vec<&str> = EVER_KNOWN.split_whitespace().collect();
        for k in &ever {
            let (t, key) = k.split_once('.').expect("table.key");
            let retired = RETIRED
                .iter()
                .any(|(rt, rk, ..)| *rt == t && (*rk == key || *rk == "*"));
            assert!(
                live.iter().any(|l| l == k) || retired,
                "{k} went without RETIRED"
            );
        }
        for k in &live {
            assert!(ever.contains(&k.as_str()), "{k}: add it to EVER_KNOWN");
        }
    }
}
