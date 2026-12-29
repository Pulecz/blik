//! One key press as blik knows it: the key, its modifiers, and how the config writes them (`ctrl+shift+a`).

use std::str::FromStr;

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
    Delete,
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

/// The signs that a key can be named by. The window has no name for any other: a key that types one (`#`, a letter with an
/// accent) comes as what it types without shift, or by its place on a US keyboard.
const SIGNS: &str = ",.;:/?'\\`|![]{}<>";

/// Those of them that come without shift, whether the keyboard asks for it or not: `?` is never `shift+?`.
const TYPED: &str = "?{}:<>|!";

impl Key {
    /// Whether a front-end can send this key ([`SIGNS`]).
    pub fn is_sent(self) -> bool {
        match self {
            Key::Char(c) => c.is_ascii_alphanumeric() || SIGNS.contains(c),
            _ => true,
        }
    }

    /// Whether shift belongs to the sign itself and is no modifier beside it ([`TYPED`]).
    pub fn is_typed_sign(self) -> bool {
        matches!(self, Key::Char(c) if TYPED.contains(c))
    }

    /// The config spelling of this key - a token [`Key::from_token`] parses back to the same key.
    pub fn config_name(self) -> String {
        match self {
            // '+' is the chord separator and ' ' is invisible; their named spellings parse back.
            Key::Char('+') => "plus".to_string(),
            Key::Char(' ') => "space".to_string(),
            Key::Char(c) => c.to_string(),
            Key::Left => "left".to_string(),
            Key::Right => "right".to_string(),
            Key::Up => "up".to_string(),
            Key::Down => "down".to_string(),
            Key::Space => "space".to_string(),
            Key::Enter => "enter".to_string(),
            Key::Esc => "esc".to_string(),
            Key::Backspace => "backspace".to_string(),
            Key::Delete => "delete".to_string(),
            Key::Tab => "tab".to_string(),
            Key::Home => "home".to_string(),
            Key::End => "end".to_string(),
            Key::PageUp => "pageup".to_string(),
            Key::PageDown => "pagedown".to_string(),
            Key::Plus => "plus".to_string(),
            Key::Minus => "minus".to_string(),
            Key::Equals => "equals".to_string(),
            Key::F(n) => format!("f{n}"),
        }
    }

    /// Parse a single key token (no modifiers): "left", "space", "plus", "f5", or a single char "l". `-` and `=` are
    /// the keys `minus` and `equals`.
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
            "delete" | "del" => Key::Delete,
            "tab" => Key::Tab,
            "home" => Key::Home,
            "end" => Key::End,
            "pageup" => Key::PageUp,
            "pagedown" => Key::PageDown,
            "plus" => Key::Plus,
            "minus" | "-" => Key::Minus,
            "equals" | "equal" | "=" => Key::Equals,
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

    /// The key's name in mpv's input.conf (`Ctrl+LEFT`, `Q`, `SPACE`, `9`), for the `keypress`
    /// command that hands a key to libmpv on a video (T-116, D-180). A shifted letter is mpv's
    /// capital; other shifted printable keys keep `Shift+` (mpv names the symbol the layout types,
    /// which blik does not know: `{` on a US Shift+[ is not reached). `None` for `super+` chords.
    pub fn mpv_name(&self) -> Option<String> {
        if self.mods.super_ {
            return None;
        }
        let mut shift = self.mods.shift;
        let base = match self.key {
            Key::Char(' ') | Key::Space => "SPACE".to_string(),
            Key::Char('#') => "SHARP".to_string(),
            Key::Char(c) if c.is_ascii_alphabetic() && shift => {
                shift = false;
                c.to_ascii_uppercase().to_string()
            }
            Key::Char(c) => {
                // `<` / `>` / `?` and the like come already shifted (D-154)
                shift &= !self.key.is_typed_sign();
                c.to_string()
            }
            Key::Left => "LEFT".to_string(),
            Key::Right => "RIGHT".to_string(),
            Key::Up => "UP".to_string(),
            Key::Down => "DOWN".to_string(),
            Key::Enter => "ENTER".to_string(),
            Key::Esc => "ESC".to_string(),
            Key::Backspace => "BS".to_string(),
            Key::Delete => "DEL".to_string(),
            Key::Tab => "TAB".to_string(),
            Key::Home => "HOME".to_string(),
            Key::End => "END".to_string(),
            Key::PageUp => "PGUP".to_string(),
            Key::PageDown => "PGDWN".to_string(),
            Key::Plus => "+".to_string(),
            Key::Minus => "-".to_string(),
            Key::Equals => "=".to_string(),
            Key::F(n) => format!("F{n}"),
        };
        let mut out = String::new();
        if self.mods.ctrl {
            out.push_str("Ctrl+");
        }
        if self.mods.alt {
            out.push_str("Alt+");
        }
        if shift {
            out.push_str("Shift+");
        }
        out.push_str(&base);
        Some(out)
    }

    /// The config spelling of the whole chord ("alt+shift+r") - exactly what a `[keys.*]` line binds it
    /// with, and it parses back to `self`. The status line shows it when an UNBOUND chord is pressed, so
    /// the user learns the spelling without docs (a satty idea, RESEARCH_satty sec 4).
    pub fn config_name(&self) -> String {
        let mut out = String::new();
        if self.mods.ctrl {
            out.push_str("ctrl+");
        }
        if self.mods.alt {
            out.push_str("alt+");
        }
        if self.mods.shift {
            out.push_str("shift+");
        }
        if self.mods.super_ {
            out.push_str("super+");
        }
        out.push_str(&self.key.config_name());
        out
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
        let key = Key::from_token(key_tok)?;
        mods.shift &= !key.is_typed_sign();
        Ok(KeyChord { key, mods })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mpv_names_follow_mpv_input_conf() {
        let ch = |k: Key, ctrl: bool, alt: bool, shift: bool| {
            KeyChord::new(
                k,
                Mods {
                    ctrl,
                    alt,
                    shift,
                    super_: false,
                },
            )
            .mpv_name()
        };
        let n = |k: Key| ch(k, false, false, false);
        assert_eq!(n(Key::Right).as_deref(), Some("RIGHT"));
        assert_eq!(n(Key::Space).as_deref(), Some("SPACE"));
        assert_eq!(n(Key::Char('m')).as_deref(), Some("m"));
        assert_eq!(n(Key::Char('9')).as_deref(), Some("9"));
        assert_eq!(n(Key::Char('.')).as_deref(), Some("."));
        assert_eq!(n(Key::Char('<')).as_deref(), Some("<"));
        assert_eq!(n(Key::PageDown).as_deref(), Some("PGDWN"));
        assert_eq!(n(Key::Delete).as_deref(), Some("DEL"));
        assert_eq!(n(Key::Backspace).as_deref(), Some("BS"));
        assert_eq!(n(Key::F(8)).as_deref(), Some("F8"));
        assert_eq!(
            ch(Key::Char('q'), false, false, true).as_deref(),
            Some("Q"),
            "a shifted letter is mpv's capital"
        );
        assert_eq!(
            ch(Key::Left, true, false, false).as_deref(),
            Some("Ctrl+LEFT")
        );
        assert_eq!(
            ch(Key::Right, false, true, true).as_deref(),
            Some("Alt+Shift+RIGHT")
        );
        assert_eq!(ch(Key::Char('?'), false, false, true).as_deref(), Some("?"));
        let sup = KeyChord::new(
            Key::Char('x'),
            Mods {
                super_: true,
                ..Mods::NONE
            },
        );
        assert_eq!(sup.mpv_name(), None);
    }

    /// T-626 (the audit's 23): a sign that names a key is the key that comes, and one that never comes is known.
    #[test]
    fn a_sign_is_the_key_that_types_it() {
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        assert_eq!(ch("-"), KeyChord::plain(Key::Minus));
        assert_eq!(ch("ctrl+="), ch("ctrl+equals"));
        for sign in SIGNS.chars() {
            let chord = ch(&sign.to_string());
            assert_eq!(chord, KeyChord::plain(Key::Char(sign)));
            assert!(chord.key.is_sent(), "{sign}");
            assert_eq!(chord.config_name().parse(), Ok(chord), "{sign}");
        }
        assert_eq!(ch("shift+?"), ch("?"), "shift is in the sign");
        assert_ne!(ch("shift+/"), ch("/"), "here it is not");
        for never in ["#", "\u{e9}", "@", "~", "\""] {
            assert!(!ch(never).key.is_sent(), "{never}");
        }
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
    fn chord_config_name_roundtrips() {
        let m = |ctrl: bool, alt: bool, shift: bool| Mods {
            ctrl,
            alt,
            shift,
            super_: false,
        };
        for chord in [
            KeyChord::plain(Key::Char('l')),
            KeyChord::plain(Key::Char('/')),
            KeyChord::new(Key::Char('r'), m(false, true, true)),
            KeyChord::new(Key::Char('k'), m(false, true, false)),
            KeyChord::new(Key::Char('p'), m(true, false, false)),
            KeyChord::new(Key::Right, m(false, false, true)),
            KeyChord::plain(Key::Plus),
            KeyChord::plain(Key::Space),
            KeyChord::plain(Key::PageDown),
            KeyChord::plain(Key::F(5)),
            KeyChord::new(Key::Enter, m(false, false, true)),
        ] {
            let spelled = chord.config_name();
            assert_eq!(
                spelled.parse::<KeyChord>().unwrap(),
                chord,
                "'{spelled}' must parse back to the chord it names"
            );
        }
        // The two chars that cannot be spelled literally fold onto their named keys.
        assert_eq!(
            KeyChord::plain(Key::Char('+'))
                .config_name()
                .parse::<KeyChord>()
                .unwrap(),
            KeyChord::plain(Key::Plus)
        );
        assert_eq!(
            KeyChord::plain(Key::Char(' '))
                .config_name()
                .parse::<KeyChord>()
                .unwrap(),
            KeyChord::plain(Key::Space)
        );
        assert_eq!(
            KeyChord::new(Key::Char('k'), m(false, true, false)).config_name(),
            "alt+k"
        );
    }
}
