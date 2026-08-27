//! The command-indirection input architecture (DESIGN O-1). Keys map to named `Command`s through a
//! per-`Mode` `Keymap`; a front-end translates its own key events into a toolkit-agnostic `KeyChord`, looks
//! up the command, and executes it. This lives in blik-core (not the egui bin) so a future TUI front-end
//! reuses the same commands + config (R-1, D-6).
//!
//! v0.1.x scope: single-key chords with modifiers, one wired mode (Viewer), TOML override. Deferred (the
//! types leave room): multi-key chord sequences + count prefixes, which-key, the command palette, presets,
//! and the Grid/Command modes.

use std::collections::HashMap;
use std::str::FromStr;

/// A named action the viewer can perform. Keys bind to these (not to functions directly), so rebinding is
/// data and every front-end shares one vocabulary. New actions are added here as features land.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Next,
    Prev,
    First,
    Last,
    ZoomIn,
    ZoomOut,
    Fit,
    ScaleFit,
    ScaleFill,
    ScaleActual,
    ScaleWidth,
    ScaleHeight,
    RotateCW,
    RotateCCW,
    TogglePlay,
    ToggleInfo,
    PanLeft,
    PanRight,
    PanUp,
    PanDown,
    Quit,
}

impl Command {
    /// The canonical lowercase name used in config files.
    pub fn name(self) -> &'static str {
        match self {
            Command::Next => "next",
            Command::Prev => "prev",
            Command::First => "first",
            Command::Last => "last",
            Command::ZoomIn => "zoom_in",
            Command::ZoomOut => "zoom_out",
            Command::Fit => "fit",
            Command::ScaleFit => "scale_fit",
            Command::ScaleFill => "scale_fill",
            Command::ScaleActual => "scale_actual",
            Command::ScaleWidth => "scale_width",
            Command::ScaleHeight => "scale_height",
            Command::RotateCW => "rotate_cw",
            Command::RotateCCW => "rotate_ccw",
            Command::TogglePlay => "toggle_play",
            Command::ToggleInfo => "toggle_info",
            Command::PanLeft => "pan_left",
            Command::PanRight => "pan_right",
            Command::PanUp => "pan_up",
            Command::PanDown => "pan_down",
            Command::Quit => "quit",
        }
    }
}

impl FromStr for Command {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Ok(match s.trim() {
            "next" => Command::Next,
            "prev" => Command::Prev,
            "first" => Command::First,
            "last" => Command::Last,
            "zoom_in" => Command::ZoomIn,
            "zoom_out" => Command::ZoomOut,
            "fit" => Command::Fit,
            "scale_fit" => Command::ScaleFit,
            "scale_fill" => Command::ScaleFill,
            "scale_actual" => Command::ScaleActual,
            "scale_width" => Command::ScaleWidth,
            "scale_height" => Command::ScaleHeight,
            "rotate_cw" => Command::RotateCW,
            "rotate_ccw" => Command::RotateCCW,
            "toggle_play" => Command::TogglePlay,
            "toggle_info" => Command::ToggleInfo,
            "pan_left" => Command::PanLeft,
            "pan_right" => Command::PanRight,
            "pan_up" => Command::PanUp,
            "pan_down" => Command::PanDown,
            "quit" => Command::Quit,
            other => return Err(format!("unknown command '{other}'")),
        })
    }
}

/// A toolkit-agnostic key. A front-end maps its own key type onto this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A printable key by its lowercase character: letters, digits, punctuation ('l', '0', '/').
    Char(char),
    Left,
    Right,
    Up,
    Down,
    Space,
    Enter,
    Esc,
    Backspace,
    Tab,
    Home,
    End,
    PageUp,
    PageDown,
    Plus,
    Minus,
    Equals,
    /// Function key F1..F24.
    F(u8),
}

impl Key {
    /// Parse a single key token (no modifiers): "left", "space", "plus", "f5", or a single char "l".
    fn from_token(tok: &str) -> Result<Key, String> {
        let t = tok.trim().to_ascii_lowercase();
        Ok(match t.as_str() {
            "left" => Key::Left,
            "right" => Key::Right,
            "up" => Key::Up,
            "down" => Key::Down,
            "space" => Key::Space,
            "enter" | "return" => Key::Enter,
            "esc" | "escape" => Key::Esc,
            "backspace" => Key::Backspace,
            "tab" => Key::Tab,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "plus" => Key::Plus,
            "minus" => Key::Minus,
            "equals" | "equal" => Key::Equals,
            _ => {
                // f1..f24 ?
                if let Some(n) = t.strip_prefix('f').and_then(|d| d.parse::<u8>().ok()) {
                    if (1..=24).contains(&n) {
                        return Ok(Key::F(n));
                    }
                }
                // single character ?
                let mut chars = t.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => Key::Char(c),
                    _ => return Err(format!("unknown key '{tok}'")),
                }
            }
        })
    }
}

/// Keyboard modifiers held with a key. `super_` is the Logo/Cmd key (not all front-ends can report it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Mods {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub super_: bool,
}

impl Mods {
    pub const NONE: Mods = Mods {
        ctrl: false,
        alt: false,
        shift: false,
        super_: false,
    };
}

/// A key plus its modifiers - the thing a keymap is keyed on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub key: Key,
    pub mods: Mods,
}

impl KeyChord {
    pub fn new(key: Key, mods: Mods) -> Self {
        KeyChord { key, mods }
    }
    pub fn plain(key: Key) -> Self {
        KeyChord {
            key,
            mods: Mods::NONE,
        }
    }
}

impl FromStr for KeyChord {
    type Err = String;
    /// "l", "ctrl+p", "shift+right", "plus". Tokens are joined by '+'; the last is the key, the rest are
    /// modifiers. The literal '+' key is written "plus" (since '+' is the separator).
    fn from_str(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s
            .split('+')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .collect();
        let (key_tok, mod_toks) = parts
            .split_last()
            .ok_or_else(|| format!("empty key chord '{s}'"))?;
        let mut mods = Mods::NONE;
        for m in mod_toks {
            match m.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => mods.ctrl = true,
                "alt" | "meta" => mods.alt = true,
                "shift" => mods.shift = true,
                "super" | "cmd" | "win" | "logo" => mods.super_ = true,
                other => return Err(format!("unknown modifier '{other}' in '{s}'")),
            }
        }
        Ok(KeyChord {
            key: Key::from_token(key_tok)?,
            mods,
        })
    }
}

/// Input mode - which keymap table is active. Only `Viewer` is wired in v0.1.x.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Viewer,
    // Grid, Command - reserved for v0.3+
}

/// Key-chord -> command tables, one per mode. Built from `defaults()` then overridden/extended by config.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keymap {
    viewer: HashMap<KeyChord, Command>,
}

impl Keymap {
    /// The built-in defaults: discoverable (arrows, Home/End, +/-, f, digits for scale modes, q/Esc) with
    /// vim-style extras (hjkl, g/G) bound alongside. Preset packs (vim/mc/emacs) come later, on top of this.
    pub fn defaults() -> Self {
        use Command::*;
        use Key::*;
        let p = KeyChord::plain;
        let s = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let binds: &[(KeyChord, Command)] = &[
            // navigation
            (p(Right), Next),
            (p(Char('l')), Next),
            (p(Char('j')), Next),
            (p(Space), Next),
            (p(Left), Prev),
            (p(Char('h')), Prev),
            (p(Char('k')), Prev),
            (p(Backspace), Prev),
            (p(Home), First),
            (p(Char('g')), First),
            (p(End), Last),
            (s(Char('g')), Last),
            // zoom
            (p(Plus), ZoomIn),
            (p(Equals), ZoomIn),
            (p(Minus), ZoomOut),
            // view reset + scale modes
            (p(Char('f')), Fit),
            (p(Char('0')), ScaleFit),
            (p(Char('1')), ScaleActual),
            (p(Char('2')), ScaleFill),
            (p(Char('3')), ScaleWidth),
            (p(Char('4')), ScaleHeight),
            // rotate
            (p(Char('r')), RotateCW),
            (s(Char('r')), RotateCCW),
            // animation + info
            (p(Char('p')), TogglePlay),
            (p(Char('i')), ToggleInfo),
            // pan
            (s(Left), PanLeft),
            (s(Right), PanRight),
            (s(Up), PanUp),
            (s(Down), PanDown),
            // quit
            (p(Char('q')), Quit),
            (p(Esc), Quit),
        ];
        let mut viewer = HashMap::new();
        for (chord, cmd) in binds {
            viewer.insert(*chord, *cmd);
        }
        Keymap { viewer }
    }

    fn table_mut(&mut self, mode: Mode) -> &mut HashMap<KeyChord, Command> {
        match mode {
            Mode::Viewer => &mut self.viewer,
        }
    }

    /// The command bound to `chord` in `mode`, if any.
    pub fn lookup(&self, mode: Mode, chord: &KeyChord) -> Option<Command> {
        match mode {
            Mode::Viewer => self.viewer.get(chord).copied(),
        }
    }

    /// Bind (or rebind) a chord.
    pub fn bind(&mut self, mode: Mode, chord: KeyChord, cmd: Command) {
        self.table_mut(mode).insert(chord, cmd);
    }

    /// Remove a binding (config command "none"/"unbind" disables a default).
    pub fn unbind(&mut self, mode: Mode, chord: &KeyChord) {
        self.table_mut(mode).remove(chord);
    }

    /// Apply `(chord_string, command_string)` config entries, overriding/extending the mode. Returns a
    /// warning per entry that failed to parse (bad key or command); those entries are skipped, never fatal.
    pub fn apply_table(&mut self, mode: Mode, entries: &[(String, String)]) -> Vec<String> {
        let mut warnings = Vec::new();
        for (k, c) in entries {
            let chord = match k.parse::<KeyChord>() {
                Ok(ch) => ch,
                Err(e) => {
                    warnings.push(e);
                    continue;
                }
            };
            let cmd_str = c.trim();
            if cmd_str == "none" || cmd_str == "unbind" {
                self.unbind(mode, &chord);
                continue;
            }
            match cmd_str.parse::<Command>() {
                Ok(cmd) => self.bind(mode, chord, cmd),
                Err(e) => warnings.push(e),
            }
        }
        warnings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_name_roundtrips() {
        for c in [
            Command::Next,
            Command::Quit,
            Command::PanLeft,
            Command::ZoomIn,
            Command::RotateCW,
            Command::RotateCCW,
            Command::ScaleFill,
            Command::ScaleActual,
            Command::ScaleWidth,
        ] {
            assert_eq!(c.name().parse::<Command>().unwrap(), c);
        }
        assert!("bogus".parse::<Command>().is_err());
    }

    #[test]
    fn chord_parse() {
        assert_eq!(
            "l".parse::<KeyChord>().unwrap(),
            KeyChord::plain(Key::Char('l'))
        );
        assert_eq!(
            "ctrl+p".parse::<KeyChord>().unwrap(),
            KeyChord::new(
                Key::Char('p'),
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                }
            )
        );
        assert_eq!(
            "shift+right".parse::<KeyChord>().unwrap(),
            KeyChord::new(
                Key::Right,
                Mods {
                    shift: true,
                    ..Mods::NONE
                }
            )
        );
        assert_eq!(
            "plus".parse::<KeyChord>().unwrap(),
            KeyChord::plain(Key::Plus)
        );
        assert_eq!(
            "f5".parse::<KeyChord>().unwrap(),
            KeyChord::plain(Key::F(5))
        );
        assert!("ctrl+".parse::<KeyChord>().is_err());
        assert!("weird+l".parse::<KeyChord>().is_err());
    }

    #[test]
    fn default_lookup() {
        let km = Keymap::defaults();
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Right)),
            Some(Command::Next)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('h'))),
            Some(Command::Prev)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('r'))),
            Some(Command::RotateCW)
        );
        assert_eq!(
            km.lookup(
                Mode::Viewer,
                &KeyChord::new(
                    Key::Char('r'),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    }
                )
            ),
            Some(Command::RotateCCW)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('2'))),
            Some(Command::ScaleFill)
        );
    }

    #[test]
    fn apply_table_overrides_and_warns_and_unbinds() {
        let mut km = Keymap::defaults();
        let w = km.apply_table(
            Mode::Viewer,
            &[
                ("space".into(), "prev".into()),
                ("q".into(), "none".into()),
                ("x".into(), "bogus_cmd".into()),
            ],
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Space)),
            Some(Command::Prev)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('q'))),
            None
        );
        assert_eq!(w.len(), 1);
    }
}
