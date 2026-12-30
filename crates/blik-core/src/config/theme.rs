//! The colours: a theme's fifteen roles ([`Palette`]), the shipped themes and the user's own, `[colors]` on top, and the
//! shades a button takes when it is hovered, pressed or selected ([`States`]).

use std::path::Path;

/// The configurable colors (`[colors]`, v0.5.1), as RGB bytes so blik-core stays toolkit-free; the
/// front-end turns them into its own color type. Defaults are the colors blik always had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// The viewer canvas behind the image.
    pub background: [u8; 3],
    /// The grid overview's background.
    pub grid_background: [u8; 3],
    /// The tree panel's background.
    pub panel_background: [u8; 3],
    /// Cursor / focus color (grid cursor ring, tree cursor + focused header).
    pub accent: [u8; 3],
    /// Marks (mark rings, the marked count, the targets line).
    pub mark: [u8; 3],
    /// A failure or refusal on the status line (D-150): amber, on the status plate.
    pub alert: [u8; 3],
    /// Text on a plate or panel: the status line, the `i` panel, the grid's labels, the toolbar's icons
    /// (T-309).
    pub text: [u8; 3],
    /// A line centred on the canvas: an empty list, a picture still on its way, the compare's
    /// reference while it decodes (T-309).
    pub dim_text: [u8; 3],
    /// A line that steps back: the tree's header and counts while the tree is not focused, egui's
    /// plain labels in menus and dialogs (T-310).
    pub faint_text: [u8; 3],
    /// A state that is on and harmless: the SLIDESHOW badge (T-309).
    pub ok: [u8; 3],
    /// The KEYS 1-9 ON plate: the 1-9 keys move files (T-309).
    pub armed: [u8; 3],
    /// The tree: a folder on another file system (T-320).
    pub tree_other_fs: [u8; 3],
    /// The tree: a folder that cannot be read (T-320).
    pub tree_unreadable: [u8; 3],
    /// The recent folders' list: a folder that is gone (T-320).
    pub tree_gone: [u8; 3],
    /// The tree: the cursor's frame while the tree is not focused (T-320).
    pub tree_cursor_idle: [u8; 3],
}

impl Default for Palette {
    fn default() -> Self {
        Palette {
            background: [0x20, 0x20, 0x24],
            grid_background: [0x16, 0x16, 0x1a],
            panel_background: [0x1c, 0x1c, 0x20],
            accent: [0x54, 0xa0, 0xf0],
            mark: [0xf0, 0xc0, 0x40],
            alert: [0xff, 0xb0, 0x00],
            text: [0xeb, 0xeb, 0xeb],
            dim_text: [0xb4, 0xb4, 0xb4],
            faint_text: [0x8c, 0x8c, 0x8c],
            ok: [0x80, 0xd0, 0x80],
            armed: [0xf0, 0x70, 0x40],
            tree_other_fs: [0x82, 0x82, 0x82],
            tree_unreadable: [0xc8, 0x5a, 0x5a],
            tree_gone: [0x6e, 0x6e, 0x6e],
            tree_cursor_idle: [0x78, 0x78, 0x78],
        }
    }
}

/// Each palette role's `[colors]` key, in the struct's order (T-309; a theme file names the same keys,
/// T-310).
pub const COLOR_KEYS: [&str; 15] = [
    "background",
    "grid_background",
    "panel_background",
    "accent",
    "mark",
    "alert",
    "text",
    "dim_text",
    "faint_text",
    "ok",
    "armed",
    "tree_other_fs",
    "tree_unreadable",
    "tree_gone",
    "tree_cursor_idle",
];

/// How a control looks on one ground, every colour made from the palette's roles by one rule
/// (T-441, D-407): the ground moved toward the text, or toward the accent, by a fixed share. A
/// theme that names its roles gets its states with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct States {
    /// A button's resting fill.
    pub rest: [u8; 3],
    /// Under the pointer: a button's fill, a row's.
    pub hover: [u8; 3],
    /// The 1 px line around a button under the pointer.
    pub hover_edge: [u8; 3],
    /// A pressed button's fill (its line is the text role).
    pub pressed: [u8; 3],
    /// A button that is on, the selected row, the tree's loaded folder.
    pub selected: [u8; 3],
    /// A line between groups, a menu's or a dialog's edge.
    pub divider: [u8; 3],
}

/// The shares of `States`. Rest, hover and divider come within three steps (of 255) of the greys
/// egui's dark look had on the dark theme's panel (50, 64, 60).
const REST_SHARE: f32 = 0.11;

const HOVER_SHARE: f32 = 0.17;

const HOVER_EDGE_SHARE: f32 = 0.6;

const PRESSED_SHARE: f32 = 0.24;

const SELECTED_SHARE: f32 = 0.3;

const DIVIDER_SHARE: f32 = 0.17;

/// The least contrast of the line around what the pointer is on.
const EDGE_FLOOR: f64 = 3.0;

/// WCAG's relative luminance of an sRGB colour.
fn luminance(rgb: [u8; 3]) -> f64 {
    let lin = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2])
}

/// WCAG's contrast ratio of two colours, 1 (the same) to 21 (black on white).
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// `ground` moved toward `ink` by `share` (0 .. 1), channel by channel.
pub fn blend(ground: [u8; 3], ink: [u8; 3], share: f32) -> [u8; 3] {
    let mut out = ground;
    for (o, i) in out.iter_mut().zip(ink) {
        *o = (f32::from(*o) + (f32::from(i) - f32::from(*o)) * share).round() as u8;
    }
    out
}

impl Palette {
    /// The states of a control that sits on `ground` (T-441).
    pub fn states(&self, ground: [u8; 3]) -> States {
        // on a mid grey the line's share falls short of 3:1, so it goes further toward the text
        let mut hover_edge = blend(ground, self.text, HOVER_EDGE_SHARE);
        for further in [0.7, 0.8, 0.9, 1.0] {
            if contrast(ground, hover_edge) >= EDGE_FLOOR {
                break;
            }
            hover_edge = blend(ground, self.text, further);
        }
        States {
            rest: blend(ground, self.text, REST_SHARE),
            hover: blend(ground, self.text, HOVER_SHARE),
            hover_edge,
            pressed: blend(ground, self.text, PRESSED_SHARE),
            selected: blend(ground, self.accent, SELECTED_SHARE),
            divider: blend(ground, self.text, DIVIDER_SHARE),
        }
    }

    /// The role a `[colors]` key names, or None for a key that is not a role.
    pub fn role_mut(&mut self, key: &str) -> Option<&mut [u8; 3]> {
        Some(match key {
            "background" => &mut self.background,
            "grid_background" => &mut self.grid_background,
            "panel_background" => &mut self.panel_background,
            "accent" => &mut self.accent,
            "mark" => &mut self.mark,
            "alert" => &mut self.alert,
            "text" => &mut self.text,
            "dim_text" => &mut self.dim_text,
            "faint_text" => &mut self.faint_text,
            "ok" => &mut self.ok,
            "armed" => &mut self.armed,
            "tree_other_fs" => &mut self.tree_other_fs,
            "tree_unreadable" => &mut self.tree_unreadable,
            "tree_gone" => &mut self.tree_gone,
            "tree_cursor_idle" => &mut self.tree_cursor_idle,
            _ => return None,
        })
    }
}

/// The shipped themes (T-310, D-324), built into the binary: `dark` (today's colours, the default),
/// `black` (for OLED screens), `grey` (a neutral mid grey around the picture, T-455) and
/// `high-contrast` (7:1 or more against a plate).
pub const THEMES: [(&str, &str); 4] = [
    ("dark", include_str!("../../themes/dark.toml")),
    ("black", include_str!("../../themes/black.toml")),
    ("grey", include_str!("../../themes/grey.toml")),
    (
        "high-contrast",
        include_str!("../../themes/high-contrast.toml"),
    ),
];

/// The theme blik starts with when `[ui] theme` is not set.
pub const DEFAULT_THEME: &str = "dark";

/// A theme for the session (T-332's `theme_*` commands, T-494's own ones): [`read_theme`]'s palette
/// with the roles that `[colors]` set (`over`) kept from `current`, as the start put `[colors]` over
/// the theme. The second value is where the theme came from.
pub fn switch_theme(
    name: &str,
    themes: Option<&Path>,
    current: &Palette,
    over: &[String],
) -> Result<(Palette, String), String> {
    let (mut next, source) = read_theme(name, themes)?;
    let mut cur = *current;
    for key in over {
        if let (Some(dst), Some(src)) = (next.role_mut(key), cur.role_mut(key)) {
            *dst = *src;
        }
    }
    Ok((next, source))
}

/// Whether `name` can name a theme: lower-case letters, digits, `-` and `_`, so it is never a path.
fn plain_theme_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// A theme's palette and where it came from (`shipped` or the file's path), read now:
/// `<themes>/NAME.toml` comes before a shipped theme of the same name. A name that is not a plain
/// word, a theme found nowhere, an unreadable or a refused file is an error that says which.
pub fn read_theme(name: &str, themes: Option<&Path>) -> Result<(Palette, String), String> {
    if !plain_theme_name(name) {
        return Err(format!(
            "{name:?}: a theme's name is lower-case letters, digits, - and _"
        ));
    }
    let user = themes.map(|d| d.join(format!("{name}.toml")));
    let (text, source) = match user.as_ref().map(|p| (p, std::fs::read_to_string(p))) {
        Some((p, Ok(t))) => (t, p.display().to_string()),
        Some((p, Err(e))) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{name:?}: cannot read {}: {e}", p.display()));
        }
        _ => match THEMES.iter().find(|(n, _)| *n == name) {
            Some((_, t)) => (t.to_string(), "shipped".to_string()),
            None => {
                let shipped: Vec<&str> = THEMES.iter().map(|(n, _)| *n).collect();
                let looked = user
                    .as_ref()
                    .map_or(String::new(), |p| format!(" nor {}", p.display()));
                return Err(format!(
                    "{name:?} is not a shipped theme ({}){looked}",
                    shipped.join(", ")
                ));
            }
        },
    };
    let palette = parse_theme(&text, &format!("theme {name} ({source})"))?;
    Ok((palette, source))
}

/// The owner's own themes (T-494): the names of `<themes>/*.toml`, sorted, without the ones named as
/// a shipped theme (those are picked by the shipped name). A file whose name cannot name a theme is
/// left out; a broken file is listed, and says what is wrong when it is picked.
pub fn own_themes(themes: &Path) -> Vec<String> {
    let Ok(dir) = std::fs::read_dir(themes) else {
        return Vec::new();
    };
    let mut names: Vec<String> = dir
        .flatten()
        .filter_map(|e| Some(e.file_name().to_str()?.strip_suffix(".toml")?.to_string()))
        .filter(|n| plain_theme_name(n) && !THEMES.iter().any(|(s, _)| s == n))
        .collect();
    names.sort();
    names
}

/// The 1-based line of `text` that sets `key` (`key = ...`), for a refusal that names its line.
fn line_of(text: &str, key: &str) -> Option<usize> {
    text.lines()
        .position(|l| {
            l.trim_start()
                .strip_prefix(key)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        })
        .map(|i| i + 1)
}

/// A theme file (T-310): every palette role as `"#rrggbb"`, nothing else. A theme is complete or
/// refused (strict config, D-324): a missing role, an unknown key or a value that is not a colour
/// is an error naming the key and its line, and no role of the file is used.
pub fn parse_theme(text: &str, label: &str) -> Result<Palette, String> {
    let table: toml::Table =
        toml::from_str(text).map_err(|e| format!("{label} is not valid TOML ({e})"))?;
    let mut palette = Palette::default();
    for (key, val) in &table {
        let at = line_of(text, key).map_or(String::new(), |n| format!(" line {n}"));
        let Some(slot) = palette.role_mut(key) else {
            return Err(format!(
                "{label}{at}: unknown key {key} (a theme names: {})",
                COLOR_KEYS.join(", ")
            ));
        };
        *slot = val
            .as_str()
            .and_then(parse_hex_color)
            .ok_or_else(|| format!("{label}{at}: {key} must be a \"#rrggbb\" string"))?;
    }
    let missing: Vec<&str> = COLOR_KEYS
        .into_iter()
        .filter(|k| !table.contains_key(*k))
        .collect();
    if !missing.is_empty() {
        return Err(format!("{label}: misses {}", missing.join(", ")));
    }
    Ok(palette)
}

/// `[ui] theme`: the named theme's palette, its name and where it came from ([`read_theme`]). One
/// that cannot be used warns and keeps the shipped dark theme.
pub(crate) fn theme_from_toml(
    table: &toml::Table,
    label: &str,
    themes: Option<&Path>,
    warnings: &mut Vec<String>,
) -> (Palette, String, String) {
    let dark = || {
        (
            Palette::default(),
            DEFAULT_THEME.to_string(),
            "shipped".to_string(),
        )
    };
    let Some(val) = table
        .get("ui")
        .and_then(|v| v.as_table())
        .and_then(|t| t.get("theme"))
    else {
        return dark();
    };
    let Some(name) = val.as_str() else {
        warnings.push(format!(
            "config: {label} [ui] theme must be a string, keeping the shipped dark theme"
        ));
        return dark();
    };
    match read_theme(name, themes) {
        Ok((palette, source)) => (palette, name.to_string(), source),
        Err(e) => {
            warnings.push(format!(
                "config: {label} [ui] theme refused: {e}; keeping the shipped dark theme"
            ));
            dark()
        }
    }
}

/// Parse `"#rrggbb"` (the `#` optional, case-insensitive).
pub fn parse_hex_color(s: &str) -> Option<[u8; 3]> {
    let hex = s.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// The `[colors]` table over the theme's palette `base` (D-324): every key is optional and sets one
/// role; a value that is not `"#rrggbb"` warns and keeps the theme's. Returns the palette and the
/// roles it set.
pub(crate) fn colors_from_toml(
    table: &toml::Table,
    base: Palette,
    label: &str,
    warnings: &mut Vec<String>,
) -> (Palette, Vec<String>) {
    let mut palette = base;
    let mut set = Vec::new();
    let Some(colors) = table.get("colors").and_then(|v| v.as_table()) else {
        return (palette, set);
    };
    let mut read = |key: &str, slot: &mut [u8; 3]| {
        let Some(val) = colors.get(key) else {
            return;
        };
        match val.as_str().and_then(parse_hex_color) {
            Some(rgb) => {
                *slot = rgb;
                set.push(key.to_string());
            }
            None => warnings.push(format!(
                "config: {label} [colors] {key} must be a \"#rrggbb\" string, keeping the theme's"
            )),
        }
    };
    for key in COLOR_KEYS {
        if let Some(slot) = palette.role_mut(key) {
            read(key, slot);
        }
    }
    (palette, set)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::read::{parse, parse_in};
    use crate::config::tests::scratch;

    #[test]
    fn a_theme_switch_keeps_the_colors_set_over_the_start_theme() {
        let dark = parse_theme(THEMES[0].1, "dark").unwrap();
        let black = parse_theme(THEMES[1].1, "black").unwrap();
        assert_ne!(dark, black);
        let mut mine = dark;
        mine.accent = [1, 2, 3];
        let switch =
            |name: &str, over: &[String]| switch_theme(name, None, &mine, over).map(|t| t.0);
        let got = switch("black", &["accent".to_string()]).unwrap();
        assert_eq!(got.accent, [1, 2, 3]);
        assert_eq!(got.background, black.background);
        assert_eq!(switch("black", &[]).unwrap(), black);
        for (name, _) in THEMES {
            assert!(switch(name, &[]).is_ok(), "{name}");
        }
        assert!(switch("pink", &[]).is_err());
    }

    #[test]
    fn every_shipped_theme_is_complete_and_dark_is_the_default() {
        for (name, text) in THEMES {
            let p = parse_theme(text, name).unwrap_or_else(|e| panic!("{e}"));
            if name == "dark" {
                assert_eq!(p, Palette::default(), "dark is today's palette");
            }
        }
        assert_eq!(THEMES[0].0, DEFAULT_THEME);
    }

    #[test]
    fn high_contrast_inks_reach_seven_to_one_on_their_plates() {
        let text = THEMES
            .iter()
            .find(|(n, _)| *n == "high-contrast")
            .unwrap()
            .1;
        let p = parse_theme(text, "high-contrast").unwrap();
        // the plate at its alpha 235 over a white picture: the lightest a plate gets
        let over_white = p
            .panel_background
            .map(|c| ((u32::from(c) * 235 + 255 * 20) / 255) as u8);
        for (role, ink) in [
            ("text", p.text),
            ("dim_text", p.dim_text),
            ("faint_text", p.faint_text),
            ("accent", p.accent),
            ("mark", p.mark),
            ("alert", p.alert),
            ("ok", p.ok),
            ("armed", p.armed),
        ] {
            for (on, bg) in [
                ("its plate over white", over_white),
                ("the panel", p.panel_background),
                ("the canvas", p.background),
                ("the grid", p.grid_background),
            ] {
                let r = contrast(ink, bg);
                assert!(r >= 7.0, "{role} on {on}: {r:.2}:1");
            }
        }
        // egui's weak text (the help's dimmed config ids): the faint text at egui's 0.6 over the panel
        let weak = p.faint_text.map(|c| (f64::from(c) * 0.6).round() as u8);
        let r = contrast(weak, p.panel_background);
        assert!(r >= 7.0, "weak text on the panel: {r:.2}:1");
        // the tree's row states on its panel (and the recent folders' list on the dialog's), T-320:
        // words at 7:1, the idle cursor's frame (no text) at 3:1
        for (role, ink, bar) in [
            ("tree_other_fs", p.tree_other_fs, 7.0),
            ("tree_unreadable", p.tree_unreadable, 7.0),
            ("tree_gone", p.tree_gone, 7.0),
            ("tree_cursor_idle", p.tree_cursor_idle, 3.0),
        ] {
            let r = contrast(ink, p.panel_background);
            assert!(r >= bar, "{role} on the panel: {r:.2}:1 (bar {bar}:1)");
        }
    }

    /// T-441: on every ground a control sits on, in every shipped theme, the words and a destructive
    /// control's alert colour (T-445) read on every state, and the states tell themselves apart.
    #[test]
    fn every_theme_s_states_read_and_differ() {
        for (name, text) in THEMES {
            let p = parse_theme(text, name).unwrap();
            // words: the high-contrast theme's own promise is 7:1
            let words = if name == "high-contrast" { 7.0 } else { 4.5 };
            let panel = p.panel_background;
            let s = p.states(panel);
            for (state, fill) in [
                ("rest", s.rest),
                ("hover", s.hover),
                ("pressed", s.pressed),
                ("selected", s.selected),
            ] {
                let r = contrast(p.text, fill);
                assert!(r >= words, "{name}: text on {state}: {r:.2}:1");
                let r = contrast(p.alert, fill);
                assert!(r >= 4.5, "{name}: alert on {state}: {r:.2}:1");
            }
            // on the grid only a cell lifts and gets its line; no words sit there
            let grid = p.grid_background;
            let cell = p.states(grid);
            for (step, a, b, least) in [
                ("rest from the panel", panel, s.rest, 1.2),
                ("hover from rest", s.rest, s.hover, 1.15),
                ("pressed from hover", s.hover, s.pressed, 1.25),
                ("selected from the panel", panel, s.selected, 1.4),
                ("the divider from the panel", panel, s.divider, 1.4),
                ("the hover line from the panel", panel, s.hover_edge, 3.0),
                ("a hovered cell from the grid", grid, cell.hover, 1.2),
                ("its line from the grid", grid, cell.hover_edge, 3.0),
            ] {
                let r = contrast(a, b);
                assert!(r >= least, "{name}: {step}: {r:.2}:1 (least {least})");
            }
        }
    }

    /// T-455: every word blik writes sits on a plate or on the panel, at 7:1; the rings sit on the
    /// grey itself, at 3:1.
    #[test]
    fn the_grey_theme_reads_on_its_plates_and_rings_its_cells() {
        let text = THEMES.iter().find(|(n, _)| *n == "grey").unwrap().1;
        let p = parse_theme(text, "grey").unwrap();
        for g in [p.background, p.grid_background] {
            assert_eq!((g[0], g[1]), (g[1], g[2]), "a neutral grey");
            for (role, ring) in [("accent", p.accent), ("mark", p.mark)] {
                let r = contrast(ring, g);
                assert!(r >= 3.0, "{role}'s ring on the grey: {r:.2}:1");
            }
        }
        // a plate at its alpha 235 over a white picture: the lightest a plate gets
        let over_white = p
            .panel_background
            .map(|c| ((u32::from(c) * 235 + 255 * 20) / 255) as u8);
        for (role, ink) in [
            ("text", p.text),
            ("dim_text", p.dim_text),
            ("accent", p.accent),
            ("mark", p.mark),
            ("alert", p.alert),
            ("ok", p.ok),
            ("armed", p.armed),
        ] {
            let r = contrast(ink, over_white);
            assert!(r >= 7.0, "{role} on its plate over white: {r:.2}:1");
        }
        for (role, ink) in [
            ("faint_text", p.faint_text),
            ("tree_other_fs", p.tree_other_fs),
            ("tree_unreadable", p.tree_unreadable),
            ("tree_gone", p.tree_gone),
        ] {
            let r = contrast(ink, p.panel_background);
            assert!(r >= 7.0, "{role} on the panel: {r:.2}:1");
        }
    }

    /// T-494: the files in themes/ by name, each pick read anew, a broken one with its line.
    #[test]
    fn own_themes_are_listed_and_read_at_each_pick() {
        let themes = scratch("own-themes");
        assert_eq!(own_themes(&themes.join("none")), Vec::<String>::new());
        let mine = THEMES[2].1.replace("\"#606060\"", "\"#505050\"");
        for name in [
            "warm.toml",
            "8bit.toml",
            "dark.toml",
            "Loud.toml",
            "a b.toml",
            "warm.toml~",
        ] {
            std::fs::write(themes.join(name), &mine).unwrap();
        }
        assert_eq!(own_themes(&themes), ["8bit", "warm"]);
        let pick = |name: &str| switch_theme(name, Some(&themes), &Palette::default(), &[]);
        let (p, source) = pick("warm").unwrap();
        assert_eq!(p.background, [0x50; 3]);
        assert!(source.ends_with("warm.toml"), "{source}");
        // a file named as a shipped theme comes first here as at the start
        assert_eq!(pick("dark").unwrap().0.background, [0x50; 3]);
        std::fs::write(themes.join("warm.toml"), mine.replace("#505050", "#404040")).unwrap();
        assert_eq!(pick("warm").unwrap().0.background, [0x40; 3]);
        std::fs::write(
            themes.join("warm.toml"),
            mine.replace("\"#505050\"", "\"grey\""),
        )
        .unwrap();
        let e = pick("warm").unwrap_err();
        let line = mine
            .lines()
            .position(|l| l.starts_with("background "))
            .unwrap()
            + 1;
        assert!(
            e.contains(&format!("warm.toml) line {line}: background must be")),
            "{e}"
        );
        assert!(
            pick("../warm").unwrap_err().contains("lower-case"),
            "never a path"
        );
    }

    #[test]
    fn a_blend_ends_at_its_two_colours() {
        let (a, b) = ([0x1c, 0x1c, 0x20], [0xeb, 0xeb, 0xeb]);
        assert_eq!(blend(a, b, 0.0), a);
        assert_eq!(blend(a, b, 1.0), b);
        assert_eq!(blend(b, a, 1.0), a);
        assert_eq!(blend([0; 3], [100, 200, 0], 0.5), [50, 100, 0]);
    }

    #[test]
    fn a_broken_theme_is_refused_with_its_line() {
        let dark = THEMES[0].1;
        let e = parse_theme(&dark.replace("ok = \"#80d080\"\n", ""), "t").unwrap_err();
        assert!(e.contains("misses ok"), "{e}");
        let e = parse_theme(&format!("{dark}glow = \"#ffffff\"\n"), "t").unwrap_err();
        let line = dark.lines().count() + 1;
        assert!(e.contains(&format!("line {line}: unknown key glow")), "{e}");
        let e = parse_theme(&dark.replace("\"#ebebeb\"", "\"white\""), "t").unwrap_err();
        let line = dark.lines().position(|l| l.starts_with("text ")).unwrap() + 1;
        assert!(e.contains(&format!("line {line}: text must be")), "{e}");
        assert!(parse_theme("text = ", "t")
            .unwrap_err()
            .contains("not valid TOML"));
    }

    #[test]
    fn colors_set_single_roles_over_the_theme() {
        let cfg = parse(
            "[ui]\ntheme = \"black\"\n[colors]\naccent = \"#102030\"\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(
            (cfg.theme.as_str(), cfg.theme_source.as_str()),
            ("black", "shipped")
        );
        assert_eq!(cfg.palette.accent, [0x10, 0x20, 0x30]);
        assert_eq!(cfg.palette.background, [0, 0, 0]);
        assert_eq!(cfg.colors_over, vec!["accent".to_string()]);
        let plain = parse("", "t");
        assert_eq!(
            (plain.theme.as_str(), plain.palette),
            ("dark", Palette::default())
        );
        assert!(plain.colors_over.is_empty());
    }

    #[test]
    fn a_user_theme_comes_first_and_a_missing_one_warns() {
        let dir = scratch("themes");
        let themes = dir.join("themes");
        std::fs::create_dir_all(&themes).unwrap();
        let mine = THEMES[0].1.replace("\"#202024\"", "\"#010101\"");
        std::fs::write(themes.join("mine.toml"), &mine).unwrap();
        std::fs::write(
            themes.join("dark.toml"),
            mine.replace("\"#010101\"", "\"#020202\""),
        )
        .unwrap();
        let cfg = parse_in("[ui]\ntheme = \"mine\"\n", "t", Some(&themes));
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.palette.background, [1, 1, 1]);
        assert!(
            cfg.theme_source.ends_with("mine.toml"),
            "{}",
            cfg.theme_source
        );
        // a user file named as a shipped theme comes first
        let cfg = parse_in("[ui]\ntheme = \"dark\"\n", "t", Some(&themes));
        assert_eq!(cfg.palette.background, [2, 2, 2]);
        for (text, says) in [
            ("[ui]\ntheme = \"nope\"\n", "is not a shipped theme"),
            ("[ui]\ntheme = \"../dark\"\n", "lower-case letters"),
            ("[ui]\ntheme = 3\n", "must be a string"),
        ] {
            let cfg = parse_in(text, "t", Some(&themes));
            assert_eq!(cfg.palette, Palette::default(), "{text}");
            assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
            assert!(cfg.warnings[0].contains(says), "{:?}", cfg.warnings);
        }
        std::fs::write(themes.join("broken.toml"), "background = \"#000000\"\n").unwrap();
        let cfg = parse_in("[ui]\ntheme = \"broken\"\n", "t", Some(&themes));
        assert_eq!(cfg.palette, Palette::default());
        assert!(cfg.warnings[0].contains("refused") && cfg.warnings[0].contains("misses"));
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn every_color_key_names_its_own_role() {
        // T-309: each key reaches one role and no other, and `[colors]` reads the new roles too
        for (k, key) in COLOR_KEYS.iter().enumerate() {
            let mut p = Palette::default();
            *p.role_mut(key).expect(key) = [1, 2, 3];
            let mut changed = 0;
            for other in COLOR_KEYS {
                if *Palette::default().role_mut(other).unwrap() != *p.role_mut(other).unwrap() {
                    changed += 1;
                }
            }
            assert_eq!(changed, 1, "{key} (number {k}) reaches {changed} roles");
        }
        assert!(Palette::default().role_mut("panel").is_none());
        let cfg = parse("[colors]\ntext = \"#010203\"\narmed = \"#040506\"\n", "t");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.palette.text, [1, 2, 3]);
        assert_eq!(cfg.palette.armed, [4, 5, 6]);
        assert_eq!(cfg.palette.dim_text, Palette::default().dim_text);
    }

    #[test]
    fn colors_parse_hex_and_keep_defaults_on_bad_values() {
        assert_eq!(parse_hex_color("#1A2b3C"), Some([0x1a, 0x2b, 0x3c]));
        assert_eq!(parse_hex_color("1a2b3c"), Some([0x1a, 0x2b, 0x3c]));
        assert_eq!(parse_hex_color("#fff"), None);
        assert_eq!(parse_hex_color("#12345g"), None);
        let cfg = parse(
            "[colors]\nbackground = \"#301010\"\naccent = \"00ff00\"\nmark = 7\n",
            "t",
        );
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        assert_eq!(cfg.palette.background, [0x30, 0x10, 0x10]);
        assert_eq!(cfg.palette.accent, [0x00, 0xff, 0x00]);
        assert_eq!(cfg.palette.mark, Palette::default().mark);
        assert_eq!(
            cfg.palette.grid_background,
            Palette::default().grid_background
        );
    }
}
