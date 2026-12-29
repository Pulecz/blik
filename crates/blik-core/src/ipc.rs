//! The IPC control protocol (T-063, D-132, DESIGN 15): the subset of mpv's JSON socket protocol a
//! controller (a media library organizer) drives blik with. One JSON object per line; a request is
//! `{"command": [name, args...], "request_id": n}`, its reply `{"request_id": n, "error": "success" |
//! "<reason>", "data": ...}`; events carry an `"event"` key. Names, shapes and error strings follow mpv,
//! so a controller that drives mpv for pictures keeps its socket code.
//!
//! This module is the toolkit-agnostic half: parsing a line into an [`IpcCommand`], encoding replies and
//! events, mpv's key names, ASS text, playlist files. The socket, the threads and running a command
//! against the window live in the front-end.

use std::str::FromStr;

use serde_json::{json, Value};

use crate::input::{Command, KeyChord};
use crate::source::ServerFields;

/// mpv's error strings (a controller compares against "success" only, but the words match mpv's).
pub const OK: &str = "success";
pub const ERR_PARAM: &str = "invalid parameter";
pub const ERR_NOT_FOUND: &str = "property not found";
pub const ERR_UNAVAILABLE: &str = "property unavailable";
pub const ERR_COMMAND: &str = "error running command";

/// How `loadlist` / `loadfile` place their items.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadMode {
    /// The list is replaced and the first new item is shown.
    Replace,
    /// Appended; the shown item stays.
    Append,
    /// Appended; shown at once if nothing was shown (an empty list).
    AppendPlay,
    /// blik's own (T-159, D-217): the list replaced and opened as compare pairs, pictures 1-2 the
    /// first pair (reference, active), 3-4 the next; an odd count is refused. Real mpv refuses the
    /// word, so a controller sends it to blik only.
    ComparePairs,
    /// blik's own (T-216, D-291): FILE is a clip screens list (`PATH<TAB>LABEL` lines, a blank line
    /// between screens), opened as video tiles one screen at a time. A list, never a `loadfile`.
    ClipScreens,
}

impl LoadMode {
    fn parse(v: Option<&Value>) -> Result<LoadMode, String> {
        match v.map(word).transpose()?.as_deref() {
            None | Some("replace") => Ok(LoadMode::Replace),
            Some("append") => Ok(LoadMode::Append),
            Some("append-play") => Ok(LoadMode::AppendPlay),
            Some("compare-pairs") => Ok(LoadMode::ComparePairs),
            Some("clip-screens") => Ok(LoadMode::ClipScreens),
            Some(other) => Err(format!("{ERR_PARAM}: unknown load mode '{other}'")),
        }
    }
}

/// The properties blik knows. Any other name may be observed (it stays null, as an unavailable property
/// does in mpv - the controller observes `time-pos`) but not set or read.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Prop {
    PlaylistPos,
    PlaylistCount,
    Path,
    Pause,
    Focused,
    ImageDisplayDuration,
    ForceMediaTitle,
    LoopFile,
    /// The playlist indexes the collage draws, in placement order; `[]` without a collage page
    /// (T-158, D-211). Read-only.
    Collage,
    /// The video tiles' layout, `grid` | `centre` | `best` | `mosaic`, on the window's and every tile's socket;
    /// null without tiles (T-170, D-229).
    TilesLayout,
    /// The tiles' own socket paths in place order (T-367, D-362), `""` for a tile without one; on the
    /// window's socket; null without tiles. A set with the same paths in another order reorders.
    TilesOrder,
    /// The clip screen shown, 1-based; null without clip screens; a set shows that screen (T-216).
    ClipScreen,
    /// The newest pick on clip screens (T-219), `{"n", "screen", "tile", "label", "path"}` or `{"n",
    /// "screen", "same": true}`; null before the first. Read-only.
    ClipPick,
    /// The last pick of each clip screen, in screen order, null where none was made (T-219). Read-only.
    ClipPicks,
    /// On a tile's own socket: the tile is out of sight, by the zoom or behind another tile's fill (T-609,
    /// D-506); false everywhere else. Read-only.
    TileHeld,
    Other(String),
}

impl Prop {
    pub fn parse(name: &str) -> Prop {
        match name {
            "playlist-pos" => Prop::PlaylistPos,
            "playlist-count" => Prop::PlaylistCount,
            "path" => Prop::Path,
            "pause" => Prop::Pause,
            "focused" => Prop::Focused,
            "image-display-duration" => Prop::ImageDisplayDuration,
            "force-media-title" => Prop::ForceMediaTitle,
            "loop-file" => Prop::LoopFile,
            "blik-collage" => Prop::Collage,
            "blik-tiles-layout" => Prop::TilesLayout,
            "blik-tiles-order" => Prop::TilesOrder,
            "blik-clip-screen" => Prop::ClipScreen,
            "blik-clip-pick" => Prop::ClipPick,
            "blik-clip-picks" => Prop::ClipPicks,
            "blik-tile-held" => Prop::TileHeld,
            other => Prop::Other(other.to_string()),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Prop::PlaylistPos => "playlist-pos",
            Prop::PlaylistCount => "playlist-count",
            Prop::Path => "path",
            Prop::Pause => "pause",
            Prop::Focused => "focused",
            Prop::ImageDisplayDuration => "image-display-duration",
            Prop::ForceMediaTitle => "force-media-title",
            Prop::LoopFile => "loop-file",
            Prop::Collage => "blik-collage",
            Prop::TilesLayout => "blik-tiles-layout",
            Prop::TilesOrder => "blik-tiles-order",
            Prop::ClipScreen => "blik-clip-screen",
            Prop::ClipPick => "blik-clip-pick",
            Prop::ClipPicks => "blik-clip-picks",
            Prop::TileHeld => "blik-tile-held",
            Prop::Other(n) => n,
        }
    }

    /// blik's own properties of a tiles window (T-170, T-216, T-219): the window's socket and each
    /// tile's answer them from blik, never from a tile's mpv. One list, so a new property cannot be
    /// missed in one of the places that route a line (journal 0303: `blik-clip-screen` went to a
    /// tile's mpv because one of two hand-kept lists lacked it).
    pub fn is_window_own(&self) -> bool {
        matches!(
            self,
            Prop::Focused
                | Prop::Collage
                | Prop::TilesLayout
                | Prop::TilesOrder
                | Prop::ClipScreen
                | Prop::ClipPick
                | Prop::ClipPicks
                | Prop::TileHeld
        )
    }
}

/// A property write, its value checked.
#[derive(Debug, Clone, PartialEq)]
pub enum SetProp {
    PlaylistPos(i64),
    Pause(bool),
    /// Seconds per picture; `None` = `inf` (hold).
    ImageDisplayDuration(Option<f32>),
    ForceMediaTitle(String),
    /// `inf` (true) holds the slideshow on the item; `no` (false) lets it advance.
    LoopFile(bool),
    /// A layout's name for the video tiles (T-170, D-229), checked where it is set (a wrong one is
    /// "invalid parameter" from blik, never a line passed on to a tile's mpv).
    TilesLayout(String),
    /// The tiles' own socket paths in their new place order (T-367, D-362); checked where it is set:
    /// the same paths as now in another order, else "invalid parameter".
    TilesOrder(Vec<String>),
    /// The clip screen to show, 1-based (T-216), checked against the screens where it is set.
    ClipScreen(i64),
    /// `http-header-fields` (T-252): what the next http:// read of a blik window's or a view tile's
    /// socket carries, in place of `--http-header-fields`; write-only (a read gets no value), so a
    /// credential set over the socket never goes back out of it.
    HttpHeaderFields(ServerFields),
}

/// `http-header-fields` as mpv takes it: one string `Name: value,...` (empty clears) or a list of
/// `Name: value` strings, each one field whole (a comma in its value stays).
fn parse_header_value(value: &Value) -> Option<Vec<(String, String)>> {
    match value {
        Value::String(s) => crate::source::parse_header_fields(s).ok(),
        Value::Null => Some(Vec::new()),
        Value::Array(items) => items
            .iter()
            .map(|item| crate::source::header_field(item.as_str()?))
            .collect(),
        _ => None,
    }
}

impl SetProp {
    /// Check a write: an unknown name is "property not found", a read-only one "property unavailable", a
    /// value of the wrong kind "invalid parameter" (mpv's words).
    pub fn parse(name: &str, value: &Value) -> Result<SetProp, &'static str> {
        if name == LOGIN {
            let fields = parse_header_value(value).ok_or(ERR_PARAM)?;
            return Ok(SetProp::HttpHeaderFields(ServerFields::new(fields)));
        }
        Ok(match Prop::parse(name) {
            Prop::PlaylistPos => SetProp::PlaylistPos(as_i64(value).ok_or(ERR_PARAM)?),
            Prop::Pause => SetProp::Pause(as_bool(value).ok_or(ERR_PARAM)?),
            Prop::ImageDisplayDuration => {
                SetProp::ImageDisplayDuration(parse_duration(value).ok_or(ERR_PARAM)?)
            }
            Prop::ForceMediaTitle => SetProp::ForceMediaTitle(match value {
                Value::String(s) => s.clone(),
                Value::Null => String::new(),
                other => other.to_string(),
            }),
            Prop::LoopFile => SetProp::LoopFile(match value {
                Value::Bool(b) => *b,
                Value::Number(n) => n.as_i64().ok_or(ERR_PARAM)? != 0,
                Value::String(s) => match s.as_str() {
                    "inf" | "yes" | "force" => true,
                    "no" => false,
                    n => n.parse::<i64>().map_err(|_| ERR_PARAM)? != 0,
                },
                _ => return Err(ERR_PARAM),
            }),
            Prop::TilesLayout => SetProp::TilesLayout(match value {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            }),
            Prop::TilesOrder => SetProp::TilesOrder(
                value
                    .as_array()
                    .ok_or(ERR_PARAM)?
                    .iter()
                    .map(|v| v.as_str().map(str::to_string).ok_or(ERR_PARAM))
                    .collect::<Result<_, _>>()?,
            ),
            Prop::ClipScreen => SetProp::ClipScreen(as_i64(value).ok_or(ERR_PARAM)?),
            Prop::PlaylistCount
            | Prop::Path
            | Prop::Focused
            | Prop::Collage
            | Prop::ClipPick
            | Prop::ClipPicks
            | Prop::TileHeld => return Err(ERR_UNAVAILABLE),
            Prop::Other(_) => return Err(ERR_NOT_FOUND),
        })
    }
}

/// `--image-display-duration` / the property: seconds (> 0), or `inf`. `None` inside = hold.
pub fn parse_duration(v: &Value) -> Option<Option<f32>> {
    match v {
        Value::Number(n) => crate::slideshow::seconds(n.as_f64()?).map(Some),
        Value::String(s) if s == "inf" => Some(None),
        Value::String(s) => crate::slideshow::seconds(s.parse().ok()?).map(Some),
        _ => None,
    }
}

/// One command a controller (or a `keybind`) asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum IpcCommand {
    /// A playlist file: one path or URL per line.
    LoadList {
        path: String,
        mode: LoadMode,
    },
    LoadFile {
        target: String,
        mode: LoadMode,
    },
    /// `loadlist FILE clip-screens-by-time [SECONDS]` (T-530): the clips of a screen matched by time, each
    /// screen begun that far into its reference.
    ClipsByTime {
        path: String,
        start: f64,
    },
    PlaylistNext,
    PlaylistPrev,
    Set(SetProp),
    Get(Prop),
    /// `cycle pause` (mpv's input.conf form; the only cycle blik has).
    CyclePause,
    Observe {
        id: i64,
        prop: Prop,
    },
    Unobserve {
        id: i64,
    },
    /// `keybind KEY CMD`: while bound, the key runs CMD instead of blik's own binding; an empty CMD or
    /// `ignore` makes the key do nothing, as in mpv.
    KeyBind {
        key: KeyChord,
        cmd: String,
    },
    /// `script-message WORDS...`: a `client-message` event to every client.
    ScriptMessage(Vec<String>),
    ShowText {
        text: String,
        ms: u64,
    },
    /// `osd-overlay ID FORMAT DATA`: `None` removes the overlay (format `none`); ASS is reduced already.
    OsdOverlay {
        id: i64,
        text: Option<String>,
    },
    Quit,
    /// `blik NAME`: any named command of blik's keymap registry.
    Blik(Command),
    /// `blik button_add ID PLACE ICON LABEL MESSAGE` (T-367, D-361): a controller's own button on the
    /// tiles window's bar or in a tile; the same ID again replaces it. The words as sent: the GUI
    /// checks them (`CtlButton::parse`, then the icon against its font), its reason on stderr under
    /// `--verbose` and "invalid parameter" in the reply, as mpv answers.
    ButtonAdd(Vec<String>),
    /// `blik button_remove ID` (T-367).
    ButtonRemove(String),
    /// `blik button_state ID off|on|lit|unlit` (T-402, D-382; T-481, D-404): a tile's socket greys
    /// its button ID on that tile (off: drawn grey, a click sends nothing) or lights it again; lit /
    /// unlit, independent of off / on, draws it amber until unlit (a bar button's on the window's
    /// socket).
    ButtonState {
        id: String,
        state: ButtonSet,
    },
    /// `blik menu_open ID TITLE FILE` (T-552, D-454): a menu on this tile, its lines from FILE.
    MenuOpen {
        id: String,
        title: String,
        path: String,
    },
    /// `blik button_done ID TEXT [fail]` (T-481, D-404): a controller's answer to a click of its
    /// button ID, on the socket the click's message went to: ends its ring, shows TEXT on a plate.
    ButtonDone {
        id: String,
        text: String,
        fail: bool,
    },
    /// `blik-tile-open SOCK [OPTION...] [--] FILE...` (T-169, D-227; options T-178, D-232): a new video
    /// tile in this window, answering on SOCK (`""` = no socket of its own), with its own mpv flags,
    /// its list the files (none = empty until a `loadlist`).
    TileOpen {
        socket: String,
        flags: TileFlags,
        files: Vec<String>,
    },
}

/// A tile's own mpv flags (T-178, D-232): what its helper was started with, never the window's.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TileFlags {
    /// `--http-header-fields`: for the server of the tile's first URL.
    pub headers: ServerFields,
    /// `--image-display-duration`: `Some(None)` = inf (hold), `None` = not named (mpv's default).
    pub duration: Option<Option<f32>>,
    /// `--log-file=PATH` (T-203, D-255): the tile's libmpv core writes its own log there.
    pub log_file: Option<String>,
    /// `--view` (T-208, D-260): the tile is a blik view (its pictures in blik's viewer, its videos
    /// in blik's core), not a bare mpv.
    pub view: bool,
}

impl TileFlags {
    /// The option words `blik-tile-open` carries (a helper's side), `--` after them when any.
    pub fn words(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !self.headers.is_empty() {
            out.push(format!("--http-header-fields={}", self.headers.as_word()));
        }
        match self.duration {
            Some(Some(secs)) => out.push(format!("--image-display-duration={secs}")),
            Some(None) => out.push("--image-display-duration=inf".to_string()),
            None => {}
        }
        if let Some(p) = &self.log_file {
            out.push(format!("--log-file={p}"));
        }
        if self.view {
            out.push("--view".to_string());
        }
        if !out.is_empty() {
            out.push("--".to_string());
        }
        out
    }

    /// The leading option words of `blik-tile-open`'s rest (after SOCK) and the files after them. A word
    /// that starts with `--` is an option until a bare `--` ends them; an unknown one is refused (fail
    /// loudly: a typo would otherwise open a file named like the flag).
    pub fn parse(rest: &[String]) -> Result<(TileFlags, Vec<String>), String> {
        let mut flags = TileFlags::default();
        let mut fields = Vec::new();
        let mut i = 0;
        while let Some(w) = rest.get(i) {
            if !w.starts_with("--") {
                break;
            }
            i += 1;
            if w == "--" {
                break;
            }
            let (name, value) = w.split_once('=').unwrap_or((w.as_str(), ""));
            match name {
                "--http-header-fields" => {
                    fields.extend(crate::source::parse_header_fields(value)?);
                }
                "--image-display-duration" => {
                    flags.duration = Some(crate::source::parse_display_duration(value)?)
                }
                "--log-file" if value.is_empty() => {
                    return Err("blik-tile-open: --log-file needs a PATH".to_string())
                }
                "--log-file" => flags.log_file = Some(value.to_string()),
                "--view" if w.contains('=') => {
                    return Err("blik-tile-open: --view takes no value".to_string())
                }
                "--view" => flags.view = true,
                _ => {
                    return Err(format!(
                        "blik-tile-open: unknown option '{name}' (--http-header-fields=, \
                         --image-display-duration=, --log-file=, --view, or -- before a file named \
                         --...)"
                    ))
                }
            }
        }
        flags.headers = ServerFields::new(fields);
        Ok((flags, rest[i..].to_vec()))
    }
}

/// A parsed request line: its id (0 when the line had none, as mpv answers) and the command, or the
/// error to reply with.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: i64,
    pub cmd: Result<IpcCommand, String>,
}

/// Where a controller's button sits (DESIGN 40.5): kept in [`crate::tiles`], since a `video` build
/// without `ipc` still keeps the (empty) lists (D-366).
pub use crate::tiles::ButtonPlace;

/// At most this many controller buttons per place and list (DESIGN 40.5; 8 until D-373), the three
/// tile places counted as one.
pub const MAX_BUTTONS: usize = 12;
/// At most this many kept tile buttons (`keep`, D-377) per list.
pub const MAX_KEPT: usize = 3;
/// A button's label (its tooltip and screen reader label), in characters.
pub const MAX_LABEL: usize = 40;
/// A button's message, in bytes.
pub const MAX_MESSAGE: usize = 200;
/// An ID, in bytes.
pub const MAX_ID: usize = 64;
/// A slow button's wait for its answer (D-404): a bare `slow`, and the most `slow=N` takes, in
/// seconds.
pub const SLOW_DEFAULT: u32 = 15;
pub const SLOW_MOST: u32 = 120;
/// A `button_done` text, in characters (D-404).
pub const MAX_DONE: usize = 60;

/// `button_state`'s last word (D-382, D-404): off / on grey a tile button or give it back, lit /
/// unlit light it, each pair independent of the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSet {
    Off,
    On,
    Lit,
    Unlit,
}

impl ButtonSet {
    pub fn name(self) -> &'static str {
        match self {
            ButtonSet::Off => "off",
            ButtonSet::On => "on",
            ButtonSet::Lit => "lit",
            ButtonSet::Unlit => "unlit",
        }
    }
}

/// A controller's button (T-367, D-361): a click sends `MESSAGE`'s words back as mpv's
/// `client-message` event, on the window's socket for a bar button, on the tile's own for a tile's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CtlButton {
    pub id: String,
    pub place: ButtonPlace,
    /// A Phosphor code point (the private use area); the GUI checks it against the carried font.
    pub icon: char,
    pub label: String,
    pub message: Vec<String>,
    /// `keep` (D-377, T-395): a tile button that stays in its row on any width, after blik's own
    /// went to the more list.
    pub keep: bool,
    /// `slow` / `slow=N` (D-404, T-481): a click rings until `button_done` or this many seconds.
    pub slow: Option<u32>,
}

impl CtlButton {
    /// `ID PLACE ICON LABEL MESSAGE [FLAG ...]`: PLACE `bar` / `tile` / `tile-video` /
    /// `tile-picture`, ICON `U+E3D4`, LABEL 1 .. 40 characters, MESSAGE 1 .. 200 bytes of words; the
    /// flags in any order, each once (D-404): `keep` on a tile button only, `slow` or `slow=N` (N 1 ..
    /// 120 seconds).
    pub fn parse(words: &[String]) -> Result<CtlButton, String> {
        if words.len() < 5 {
            return Err(format!(
                "button_add: ID PLACE ICON LABEL MESSAGE [keep] [slow|slow=N], got {} words",
                words.len()
            ));
        }
        let (words, flags) = words.split_at(5);
        let (mut keep, mut slow) = (false, None);
        for flag in flags {
            match flag.as_str() {
                "keep" if keep => return Err("button_add: `keep` twice".into()),
                "keep" => keep = true,
                w if w == "slow" || w.starts_with("slow=") => {
                    if slow.is_some() {
                        return Err("button_add: `slow` twice".into());
                    }
                    slow = Some(match w.strip_prefix("slow=") {
                        None => SLOW_DEFAULT,
                        Some(n) => n
                            .parse::<u32>()
                            .ok()
                            .filter(|n| (1..=SLOW_MOST).contains(n))
                            .ok_or_else(|| {
                                format!(
                                    "button_add: slow=N takes 1 .. {SLOW_MOST} seconds, got '{w}'"
                                )
                            })?,
                    });
                }
                other => {
                    return Err(format!(
                        "button_add: a word after MESSAGE is keep, slow or slow=N, got '{other}'"
                    ))
                }
            }
        }
        let [id, place, icon, label, message] = words else {
            return Err("button_add: ID PLACE ICON LABEL MESSAGE, five words".into());
        };
        if !is_id(id) {
            return Err(format!(
                "button_add: an ID is 1 .. {MAX_ID} bytes, no spaces"
            ));
        }
        let place = match place.as_str() {
            "bar" => ButtonPlace::Bar,
            "tile" => ButtonPlace::Tile,
            "tile-video" => ButtonPlace::TileVideo,
            "tile-picture" => ButtonPlace::TilePicture,
            other => {
                return Err(format!(
                    "button_add: place '{other}' is not bar, tile, tile-video or tile-picture"
                ))
            }
        };
        if keep && place == ButtonPlace::Bar {
            return Err(
                "button_add: `keep` is for a tile button; the bar keeps every button".into(),
            );
        }
        let icon = icon
            .strip_prefix("U+")
            .and_then(|h| u32::from_str_radix(h, 16).ok())
            .and_then(char::from_u32)
            .filter(|c| ('\u{e000}'..='\u{f8ff}').contains(c))
            .ok_or_else(|| {
                format!("button_add: icon '{icon}' is not a Phosphor code point U+E000 .. U+F8FF")
            })?;
        let chars = label.chars().count();
        if chars == 0 || chars > MAX_LABEL || label.chars().any(char::is_control) {
            return Err(format!(
                "button_add: a label is 1 .. {MAX_LABEL} characters"
            ));
        }
        let message_words: Vec<String> = split_words(message)
            .into_iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
        if message.len() > MAX_MESSAGE || message_words.is_empty() {
            return Err(format!(
                "button_add: a message is 1 .. {MAX_MESSAGE} bytes of words"
            ));
        }
        Ok(CtlButton {
            id: id.clone(),
            place,
            icon,
            label: label.clone(),
            message: message_words,
            keep,
            slow,
        })
    }
}

/// Whether `id` can name a button or a menu: it is printed and sent back, so it holds nothing a terminal obeys (T-572).
fn is_id(id: &str) -> bool {
    (1..=MAX_ID).contains(&id.len())
        && !id.chars().any(|c| c.is_whitespace() || crate::say::acts(c))
}

/// Parse one line from the socket. A line that is not a JSON object with a `command` array is an error
/// reply (mpv also takes input.conf text lines; blik does not).
pub fn parse_request(line: &str) -> Request {
    let v: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(_) => {
            return Request {
                id: 0,
                cmd: Err(ERR_PARAM.to_string()),
            }
        }
    };
    let id = v.get("request_id").and_then(as_i64).unwrap_or(0);
    let cmd = match v.get("command") {
        Some(Value::Array(args)) => parse_command(args),
        _ => Err(ERR_PARAM.to_string()),
    };
    Request { id, cmd }
}

/// mpv's name for the header fields of every http request: a login.
pub const LOGIN: &str = "http-header-fields";

/// mpv's word before a command that has `${...}` read in all its words.
const EXPANDS: &str = "expand-properties";

/// Whether a command among these of keys (`KEY COMMAND`, `;` between two, one key a line) has `${...}` in more than a text
/// that is shown.
fn puts_together(commands: &str) -> bool {
    commands.split(['\n', ';']).any(|c| {
        let mut words = c.split_whitespace().map(|w| w.trim_matches(['"', '\'']));
        let shown = |w: &str| ["show-text", "show_text", "print-text", "print_text"].contains(&w);
        // the key, a section's `{name}` and mpv's words before a command
        let command = words.find(|w| shown(w) || w.contains("${"));
        c.contains("${") && !command.is_some_and(shown)
    })
}

/// Whether mpv would read other letters in these commands than stand there: it turns `\x6c` and `\u006c` into an `l` when
/// the key is pressed, long after blik looked for the names it refuses (auditer 8c45b38f).
fn spelled_in_numbers(commands: &str) -> bool {
    ["\\x", "\\u", "\\U"].iter().any(|e| commands.contains(e))
}

/// mpv's words that may stand before a command.
const PREFIXES: [&str; 12] = [
    "no-osd",
    "osd-auto",
    "osd-bar",
    "osd-msg",
    "osd-msg-bar",
    "raw",
    EXPANDS,
    "repeatable",
    "nonrepeatable",
    "nonscalable",
    "async",
    "sync",
];

/// The command among `words` by mpv's reading, the words before it left out, and what follows it.
fn command_of(words: &[String]) -> (String, &[String]) {
    let mut rest = words;
    while let Some((first, after)) = rest.split_first() {
        if !PREFIXES.contains(&first.as_str()) {
            return (first.replace('_', "-"), after);
        }
        rest = after;
    }
    (String::new(), rest)
}

/// Whether `words` may go to a video's core as they are (T-578, D-474). Not one that names the login, in whatever spelling
/// (`options/...`, `change-list`, `${...}`): blik alone sets it, and nothing reads it back. Not one that loads a file: that
/// goes through `playable`. Not one whose names mpv puts together itself, from `${...}` (T-585) or from numbers (T-591):
/// nobody could say what it names. That keeps mistakes away and no enemy: who may write to a tile's socket has mpv's other
/// commands, `run` among them (SECURITY.md).
pub fn for_core(words: &[String]) -> Result<(), String> {
    let (name, rest) = command_of(words);
    let before = &words[..words.len() - rest.len()];
    if words.iter().any(|w| w.contains(LOGIN)) {
        return Err(if name.starts_with("get-property") {
            ERR_UNAVAILABLE.to_string()
        } else {
            format!("{ERR_PARAM}: {LOGIN} is set whole, by set_property, and never read back")
        });
    }
    let loads = |w: &str| ["loadfile", "loadlist"].contains(&w);
    // the commands of keys, run later, whatever login the player holds then
    let nested = ["keybind", "define-section", "load-input-conf"].contains(&name.as_str());
    if before.iter().any(|w| w == EXPANDS) || (nested && rest.iter().any(|w| puts_together(w))) {
        return Err(format!(
            "{ERR_PARAM}: ${{...}} stands in the text of show-text and print-text only"
        ));
    }
    if nested && rest.iter().any(|w| spelled_in_numbers(w)) {
        return Err(format!(
            "{ERR_PARAM}: a key's command has its letters as they are, without \\x.. and \\u...."
        ));
    }
    if nested && rest.iter().any(|w| crate::source::names_address(w)) {
        return Err(format!("{ERR_PARAM}: a key's command names no web address"));
    }
    let nested = nested && (rest.iter()).any(|w| w.contains("loadfile") || w.contains("loadlist"));
    if loads(&name) || nested {
        return Err(format!(
            "{ERR_PARAM}: blik loads files itself: loadfile FILE [replace|append|append-play]"
        ));
    }
    Ok(())
}

/// The command that adds a sound, a picture or a subtitle file to what plays, with its words, when `words` are one.
pub fn adds_track(words: &[String]) -> Option<(&'static str, &[String])> {
    let (name, rest) = command_of(words);
    let known = ["sub-add", "audio-add", "video-add"];
    let cmd = known.into_iter().find(|k| *k == name)?;
    (!rest.is_empty()).then_some((cmd, rest))
}

/// Parse a command from its words (a JSON array, or a `keybind` command split by [`split_words`]).
pub fn parse_command(args: &[Value]) -> Result<IpcCommand, String> {
    let name = args.first().map(word).transpose()?.unwrap_or_default();
    // these words never go to a core; every other one that names the login is refused, but the one that sets it
    let own = [
        "loadfile",
        "loadlist",
        "keybind",
        "script-message",
        "blik",
        "blik-tile-open",
    ];
    let sets = ["set_property", "set", "set_property_string"].contains(&name.as_str())
        && args.len() == 3
        && args[1] == LOGIN;
    if !own.contains(&name.as_str()) && !sets {
        let words: Vec<String> = args.iter().map(text_of).collect();
        if words.iter().any(|w| w.contains(LOGIN)) {
            for_core(&words)?;
        }
    }
    let arg = |i: usize| -> Result<&Value, String> {
        args.get(i)
            .ok_or_else(|| format!("{name}: argument {i} missing"))
    };
    Ok(match name.as_str() {
        "loadlist" if args.get(2).and_then(Value::as_str) == Some("clip-screens-by-time") => {
            IpcCommand::ClipsByTime {
                path: word(arg(1)?)?,
                start: match args.get(3) {
                    None => 0.0,
                    Some(v) => v
                        .as_f64()
                        .or_else(|| v.as_str()?.trim().parse().ok())
                        .filter(|s| s.is_finite() && *s >= 0.0)
                        .ok_or(ERR_PARAM)?,
                },
            }
        }
        "loadlist" => IpcCommand::LoadList {
            path: word(arg(1)?)?,
            mode: LoadMode::parse(args.get(2))?,
        },
        "loadfile" if args.len() > 4 => {
            return Err(format!(
                "{ERR_PARAM}: loadfile: blik takes no options of a file"
            ))
        }
        "loadfile" => IpcCommand::LoadFile {
            target: word(arg(1)?)?,
            mode: LoadMode::parse(args.get(2))?,
        },
        "playlist-next" => IpcCommand::PlaylistNext,
        "playlist-prev" => IpcCommand::PlaylistPrev,
        "set_property" | "set" | "set_property_string" => {
            let prop = word(arg(1)?)?;
            IpcCommand::Set(SetProp::parse(&prop, arg(2)?).map_err(str::to_string)?)
        }
        "get_property" | "get_property_string" => IpcCommand::Get(Prop::parse(&word(arg(1)?)?)),
        "cycle" => match word(arg(1)?)?.as_str() {
            "pause" => IpcCommand::CyclePause,
            other => return Err(format!("cycle: '{other}' is not a property blik cycles")),
        },
        "observe_property" | "observe_property_string" => IpcCommand::Observe {
            id: as_i64(arg(1)?).ok_or(ERR_PARAM)?,
            prop: Prop::parse(&word(arg(2)?)?),
        },
        "unobserve_property" => IpcCommand::Unobserve {
            id: as_i64(arg(1)?).ok_or(ERR_PARAM)?,
        },
        "keybind" => IpcCommand::KeyBind {
            key: mpv_key(&word(arg(1)?)?)?,
            cmd: match args.get(2) {
                Some(v) => word(v)?,
                None => String::new(),
            },
        },
        "script-message" => {
            IpcCommand::ScriptMessage(args[1..].iter().map(word).collect::<Result<_, _>>()?)
        }
        "show-text" => IpcCommand::ShowText {
            text: word(arg(1)?)?,
            ms: match args.get(2).and_then(as_i64) {
                Some(ms) if ms >= 0 => ms as u64,
                _ => 1000, // mpv's osd-duration default
            },
        },
        "osd-overlay" => {
            let id = as_i64(arg(1)?).ok_or(ERR_PARAM)?;
            match word(arg(2)?)?.as_str() {
                "none" => IpcCommand::OsdOverlay { id, text: None },
                "ass-events" => IpcCommand::OsdOverlay {
                    id,
                    text: Some(ass_to_plain(&match args.get(3) {
                        Some(v) => word(v)?,
                        None => String::new(),
                    })),
                },
                other => return Err(format!("osd-overlay: unknown format '{other}'")),
            }
        }
        "quit" | "quit-watch-later" => IpcCommand::Quit,
        "blik" => {
            let cmd = word(arg(1)?)?;
            match cmd.as_str() {
                "button_add" => {
                    IpcCommand::ButtonAdd(args[2..].iter().map(word).collect::<Result<_, _>>()?)
                }
                "button_remove" => IpcCommand::ButtonRemove(word(arg(2)?)?),
                "button_state" => {
                    let id = word(arg(2)?)?;
                    let state = match word(arg(3)?)?.as_str() {
                        "on" => ButtonSet::On,
                        "off" => ButtonSet::Off,
                        "lit" => ButtonSet::Lit,
                        "unlit" => ButtonSet::Unlit,
                        other => {
                            return Err(format!(
                                "{ERR_PARAM}: button_state: '{other}' is not off, on, lit or unlit"
                            ));
                        }
                    };
                    if args.len() > 4 {
                        return Err(format!(
                            "{ERR_PARAM}: button_state: ID off|on|lit|unlit, no more words"
                        ));
                    }
                    IpcCommand::ButtonState { id, state }
                }
                "menu_open" => {
                    let words: Vec<String> =
                        args[2..].iter().map(word).collect::<Result<_, _>>()?;
                    let n = words.len();
                    let [id, title, path] = <[String; 3]>::try_from(words).map_err(|_| {
                        format!("{ERR_PARAM}: menu_open: ID TITLE FILE, got {n} words")
                    })?;
                    if !is_id(&id) {
                        return Err(format!(
                            "{ERR_PARAM}: menu_open: an ID is 1 .. {MAX_ID} bytes, no spaces"
                        ));
                    }
                    IpcCommand::MenuOpen { id, title, path }
                }
                // T-481 (D-404): the reasons after mpv's word, as `button_add`'s (D-390)
                "button_done" => {
                    let id = word(arg(2)?)?;
                    let text = word(arg(3)?)?;
                    let fail = match args.get(4).map(word).transpose()?.as_deref() {
                        None => false,
                        Some("fail") => true,
                        Some(other) => {
                            return Err(format!(
                                "{ERR_PARAM}: button_done: a word after TEXT is `fail`, got '{other}'"
                            ));
                        }
                    };
                    if args.len() > 5 {
                        return Err(format!(
                            "{ERR_PARAM}: button_done: ID TEXT [fail], no more words"
                        ));
                    }
                    let chars = text.chars().count();
                    if chars == 0 || chars > MAX_DONE || text.chars().any(char::is_control) {
                        return Err(format!(
                            "{ERR_PARAM}: button_done: a text is 1 .. {MAX_DONE} characters on one line"
                        ));
                    }
                    IpcCommand::ButtonDone { id, text, fail }
                }
                _ => IpcCommand::Blik(Command::from_str(&cmd)?),
            }
        }
        "blik-tile-open" => {
            let socket = word(arg(1)?)?;
            let rest: Vec<String> = args[2..].iter().map(word).collect::<Result<_, _>>()?;
            let (flags, files) = TileFlags::parse(&rest)?;
            IpcCommand::TileOpen {
                socket,
                flags,
                files,
            }
        }
        "" => return Err(ERR_PARAM.to_string()),
        other => return Err(format!("unknown command '{other}'")),
    })
}

/// The reply line to a request (no trailing newline).
pub fn reply(id: i64, result: Result<Value, String>) -> String {
    match result {
        Ok(data) => json!({"request_id": id, "error": OK, "data": data}).to_string(),
        Err(e) => json!({"request_id": id, "error": e}).to_string(),
    }
}

/// A `property-change` event line; `Value::Null` sends no `data` (mpv's form for an unavailable value).
pub fn event_property(id: i64, name: &str, data: &Value) -> String {
    if data.is_null() {
        json!({"event": "property-change", "id": id, "name": name}).to_string()
    } else {
        json!({"event": "property-change", "id": id, "name": name, "data": data}).to_string()
    }
}

/// A `client-message` event line (a bound key's `script-message`).
pub fn event_client_message(args: &[String]) -> String {
    json!({"event": "client-message", "args": args}).to_string()
}

/// The `shutdown` event line, sent to every client before blik exits.
pub fn event_shutdown() -> String {
    json!({"event": "shutdown"}).to_string()
}

/// A tile's `blik-shown` event (T-486, D-405), to the `--tile-into` helper that opened it: an item
/// the tile made current drew its first frame; its place in the tile's list, `video` or `picture`,
/// when it was asked for and when drawn, unix ms.
pub fn event_shown(index: usize, kind: &str, asked_ms: u64, shown_ms: u64) -> String {
    json!({
        "event": "blik-shown",
        "index": index,
        "kind": kind,
        "asked_unix_ms": asked_ms,
        "shown_unix_ms": shown_ms,
    })
    .to_string()
}

/// A `blik-shown` event's fields (index, kind, asked, shown); None for any other line or one short
/// of a field.
pub fn shown_of(v: &Value) -> Option<(usize, String, u64, u64)> {
    if v.get("event")?.as_str()? != "blik-shown" {
        return None;
    }
    Some((
        usize::try_from(v.get("index")?.as_u64()?).ok()?,
        v.get("kind")?.as_str()?.to_string(),
        v.get("asked_unix_ms")?.as_u64()?,
        v.get("shown_unix_ms")?.as_u64()?,
    ))
}

/// mpv's key names onto blik's chords: `Tab`, `ENTER`, `BS`, `PGUP`, `Ctrl+x`, `1`; a single uppercase
/// letter is shift + that letter, as in mpv's input.conf.
pub fn mpv_key(name: &str) -> Result<KeyChord, String> {
    let parts: Vec<&str> = name.split('+').collect();
    // A lone "+" splits into two empty parts: that is the plus key.
    let (key, mods) = match parts.split_last() {
        Some((k, m)) if !k.is_empty() => (k.to_string(), m.to_vec()),
        _ if name.ends_with('+') => ("plus".to_string(), {
            let m: Vec<&str> = name.strip_suffix('+').unwrap_or(name).split('+').collect();
            m.into_iter().filter(|p| !p.is_empty()).collect()
        }),
        _ => return Err(format!("keybind: empty key '{name}'")),
    };
    let mut chord: Vec<String> = Vec::new();
    for m in mods {
        chord.push(match m.to_ascii_lowercase().as_str() {
            "shift" => "shift".to_string(),
            "ctrl" => "ctrl".to_string(),
            "alt" | "meta" => "alt".to_string(),
            other => return Err(format!("keybind: unknown modifier '{other}' in '{name}'")),
        });
    }
    let mut chars = key.chars();
    let tok = match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_uppercase() => {
            chord.push("shift".to_string());
            c.to_ascii_lowercase().to_string()
        }
        (Some(c), None) => c.to_string(),
        _ => match key.to_ascii_lowercase().as_str() {
            "bs" => "backspace".to_string(),
            "del" => "delete".to_string(),
            "pgup" => "pageup".to_string(),
            "pgdwn" => "pagedown".to_string(),
            "sharp" => "#".to_string(),
            "kp_enter" => "enter".to_string(),
            other => other.to_string(),
        },
    };
    chord.push(tok);
    let chord = chord.join("+").parse::<KeyChord>()?;
    // T-626: mpv has a name for every sign, the window sends the key under it
    if !chord.key.is_sent() {
        return Err(format!(
            "keybind: no key comes as '{name}', name the key (Shift+3)"
        ));
    }
    Ok(chord)
}

/// mpv ASS text as plain text: override blocks `{...}` dropped, `\N` / `\n` line breaks, `\h` a space.
pub fn ass_to_plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    let mut depth = 0usize;
    while let Some(c) = chars.next() {
        match c {
            '{' => depth += 1,
            '}' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            '\\' => match chars.peek() {
                Some('N') | Some('n') => {
                    chars.next();
                    out.push('\n');
                }
                Some('h') => {
                    chars.next();
                    out.push(' ');
                }
                Some('{') | Some('}') | Some('\\') => out.push(chars.next().unwrap_or('\\')),
                _ => out.push('\\'),
            },
            _ => out.push(c),
        }
    }
    out
}

/// Split an input.conf command line (`script-message ctl rate 1`, `show-text "a b" 500`) into words:
/// whitespace separated, double quotes group, a backslash escapes inside quotes.
pub fn split_words(s: &str) -> Vec<Value> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_word = false;
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                in_word = true;
                while let Some(q) = chars.next() {
                    match q {
                        '"' => break,
                        '\\' => {
                            if let Some(e) = chars.next() {
                                cur.push(match e {
                                    'n' => '\n',
                                    other => other,
                                });
                            }
                        }
                        other => cur.push(other),
                    }
                }
            }
            c if c.is_whitespace() => {
                if in_word {
                    out.push(Value::String(std::mem::take(&mut cur)));
                    in_word = false;
                }
            }
            other => {
                in_word = true;
                cur.push(other);
            }
        }
    }
    if in_word {
        out.push(Value::String(cur));
    }
    out
}

/// A word argument: a string as is, a number or bool in its JSON spelling.
fn word(v: &Value) -> Result<String, String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        Value::Bool(b) => Ok(if *b { "yes" } else { "no" }.to_string()),
        _ => Err(ERR_PARAM.to_string()),
    }
}

/// A word as text, whatever its kind: mpv gets the same.
pub fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.to_string(),
        other => other.to_string(),
    }
}

/// An integer argument: a JSON number or a numeric string (input.conf words are strings).
fn as_i64(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// A flag argument: a JSON bool, or mpv's `yes` / `no` (and `true` / `false`).
fn as_bool(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match s.as_str() {
            "yes" | "true" => Some(true),
            "no" | "false" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{Key, Mods};

    fn cmd(line: &str) -> Result<IpcCommand, String> {
        parse_request(line).cmd
    }

    #[test]
    fn requests_parse_with_their_ids_and_a_controllers_shapes() {
        let r =
            parse_request(r#"{"command":["observe_property",2,"playlist-pos"],"request_id":7}"#);
        assert_eq!(r.id, 7);
        assert_eq!(
            r.cmd,
            Ok(IpcCommand::Observe {
                id: 2,
                prop: Prop::PlaylistPos
            })
        );
        assert_eq!(
            cmd(r#"{"command":["loadlist","/run/x.pl","replace"],"request_id":1}"#),
            Ok(IpcCommand::LoadList {
                path: "/run/x.pl".into(),
                mode: LoadMode::Replace
            })
        );
        assert_eq!(
            cmd(r#"{"command":["loadlist","/run/pairs.txt","compare-pairs"]}"#),
            Ok(IpcCommand::LoadList {
                path: "/run/pairs.txt".into(),
                mode: LoadMode::ComparePairs
            })
        );
        for (start, secs) in [("", 0.0), (",90.5", 90.5), (",\"7\"", 7.0)] {
            assert_eq!(
                cmd(&format!(
                    r#"{{"command":["loadlist","/run/copies.txt","clip-screens-by-time"{start}]}}"#
                )),
                Ok(IpcCommand::ClipsByTime {
                    path: "/run/copies.txt".into(),
                    start: secs
                })
            );
        }
        for start in ["-1", "\"soon\"", "null"] {
            let line = format!(
                r#"{{"command":["loadlist","/run/copies.txt","clip-screens-by-time",{start}]}}"#
            );
            assert_eq!(cmd(&line), Err(ERR_PARAM.to_string()), "{start}");
        }
        assert_eq!(
            cmd(r#"{"command":["loadlist","/run/screens.txt","clip-screens"]}"#),
            Ok(IpcCommand::LoadList {
                path: "/run/screens.txt".to_string(),
                mode: LoadMode::ClipScreens
            })
        );
        assert_eq!(
            cmd(r#"{"command":["set_property","blik-clip-screen",2]}"#),
            Ok(IpcCommand::Set(SetProp::ClipScreen(2)))
        );
        assert_eq!(
            cmd(r#"{"command":["get_property","blik-clip-screen"]}"#),
            Ok(IpcCommand::Get(Prop::ClipScreen))
        );
        assert_eq!(
            cmd(r#"{"command":["get_property","blik-clip-pick"]}"#),
            Ok(IpcCommand::Get(Prop::ClipPick))
        );
        assert_eq!(
            cmd(r#"{"command":["get_property","blik-clip-picks"]}"#),
            Ok(IpcCommand::Get(Prop::ClipPicks))
        );
        assert_eq!(
            cmd(r#"{"command":["loadfile","http://h/blob/ab","append-play"]}"#),
            Ok(IpcCommand::LoadFile {
                target: "http://h/blob/ab".into(),
                mode: LoadMode::AppendPlay
            })
        );
        assert_eq!(
            cmd(r#"{"command":["set_property","playlist-pos",3]}"#),
            Ok(IpcCommand::Set(SetProp::PlaylistPos(3)))
        );
        assert_eq!(
            cmd(r#"{"command":["set_property","pause",true]}"#),
            Ok(IpcCommand::Set(SetProp::Pause(true)))
        );
        assert_eq!(
            cmd(r#"{"command":["set_property","loop-file","inf"]}"#),
            Ok(IpcCommand::Set(SetProp::LoopFile(true)))
        );
        assert_eq!(
            cmd(r#"{"command":["set_property","loop-file","no"]}"#),
            Ok(IpcCommand::Set(SetProp::LoopFile(false)))
        );
        // the tiles' layout (D-229): get and set by name, checked by blik where it is set
        assert_eq!(
            cmd(r#"{"command":["get_property","blik-tiles-layout"]}"#),
            Ok(IpcCommand::Get(Prop::TilesLayout))
        );
        assert_eq!(
            cmd(r#"{"command":["set_property","blik-tiles-layout","centre"]}"#),
            Ok(IpcCommand::Set(SetProp::TilesLayout("centre".to_string())))
        );
        // a tile out of sight (D-506): read, never set
        assert_eq!(
            cmd(r#"{"command":["get_property","blik-tile-held"]}"#),
            Ok(IpcCommand::Get(Prop::TileHeld))
        );
        assert_eq!(
            SetProp::parse("blik-tile-held", &json!(true)),
            Err(ERR_UNAVAILABLE)
        );
        assert_eq!(
            cmd(r#"{"command":["show-text","playing 3",4000]}"#),
            Ok(IpcCommand::ShowText {
                text: "playing 3".into(),
                ms: 4000
            })
        );
        assert_eq!(
            cmd(r#"{"command":["osd-overlay",42,"ass-events","{\\b1}T{\\b0}\\Nline"]}"#),
            Ok(IpcCommand::OsdOverlay {
                id: 42,
                text: Some("T\nline".into())
            })
        );
        assert_eq!(
            cmd(r#"{"command":["osd-overlay",42,"none",""]}"#),
            Ok(IpcCommand::OsdOverlay { id: 42, text: None })
        );
        assert_eq!(
            cmd(r#"{"command":["keybind","Tab","script-message ctl info"]}"#),
            Ok(IpcCommand::KeyBind {
                key: KeyChord::plain(Key::Tab),
                cmd: "script-message ctl info".into()
            })
        );
        assert_eq!(cmd(r#"{"command":["quit"]}"#), Ok(IpcCommand::Quit));
        // T-169, D-227: a tile's socket and its files; no socket word is an error, no file an empty list
        assert_eq!(
            cmd(r#"{"command":["blik-tile-open","/run/t1.sock","a.mp4","b.mkv"]}"#),
            Ok(IpcCommand::TileOpen {
                socket: "/run/t1.sock".to_string(),
                flags: TileFlags::default(),
                files: vec!["a.mp4".to_string(), "b.mkv".to_string()],
            })
        );
        assert_eq!(
            cmd(r#"{"command":["blik-tile-open",""]}"#),
            Ok(IpcCommand::TileOpen {
                socket: String::new(),
                flags: TileFlags::default(),
                files: Vec::new(),
            })
        );
        assert_eq!(
            cmd(r#"{"command":["blik-tile-open"]}"#),
            Err("blik-tile-open: argument 1 missing".to_string())
        );
        // T-178, D-232: the tile's own header fields and duration before the files, `--` ends them
        assert_eq!(
            cmd(
                r#"{"command":["blik-tile-open","/run/t1.sock","--http-header-fields=Authorization: Bearer t1","--image-display-duration=inf","--","--odd.png","b.png"]}"#
            ),
            Ok(IpcCommand::TileOpen {
                socket: "/run/t1.sock".to_string(),
                flags: TileFlags {
                    headers: ServerFields::new(vec![("Authorization".into(), "Bearer t1".into())]),
                    duration: Some(None),
                    log_file: None,
                    view: false,
                },
                files: vec!["--odd.png".to_string(), "b.png".to_string()],
            })
        );
        // an unknown option, a bad value: refused, never opened as files
        assert!(
            cmd(r#"{"command":["blik-tile-open","","--loop=inf","a.gif"]}"#)
                .unwrap_err()
                .contains("unknown option '--loop'")
        );
        assert!(
            cmd(r#"{"command":["blik-tile-open","","--image-display-duration=0","a.png"]}"#)
                .unwrap_err()
                .contains("seconds (> 0) or inf")
        );
        assert!(
            cmd(r#"{"command":["blik-tile-open","","--http-header-fields=nocolon","a.png"]}"#)
                .unwrap_err()
                .contains("is not 'Name: value'")
        );
        assert_eq!(
            cmd(r#"{"command":["blik","move_to_3"]}"#),
            Ok(IpcCommand::Blik(Command::MoveToTarget(3)))
        );
        // No request_id: mpv answers with 0.
        assert_eq!(parse_request(r#"{"command":["playlist-next"]}"#).id, 0);
    }

    #[test]
    fn bad_requests_are_errors_never_panics() {
        for line in [
            "",
            "not json",
            "[1,2]",
            r#"{"command":"quit"}"#,
            r#"{"command":[]}"#,
            r#"{"command":["frobnicate"]}"#,
            r#"{"command":["loadlist"]}"#,
            r#"{"command":["loadlist","/x","sideways"]}"#,
            r#"{"command":["set_property","playlist-pos","three"]}"#,
            r#"{"command":["set_property","pause","maybe"]}"#,
            r#"{"command":["observe_property","x","pause"]}"#,
            r#"{"command":["keybind","Hyper+x","quit"]}"#,
            r#"{"command":["osd-overlay",1,"svg","x"]}"#,
            r#"{"command":["blik","no_such_command"]}"#,
            r#"{"command":[{"a":1}]}"#,
        ] {
            assert!(cmd(line).is_err(), "{line}");
        }
    }

    #[test]
    fn header_fields_set_over_a_socket_parse_as_mpv_and_never_print_a_value() {
        // T-252: one string as `--http-header-fields`, a list with each field whole, "" clears
        let set = SetProp::parse(
            "http-header-fields",
            &json!("Authorization: Bearer t1,X-A: b"),
        );
        let fields = vec![
            ("Authorization".to_string(), "Bearer t1".to_string()),
            ("X-A".to_string(), "b".to_string()),
        ];
        assert_eq!(
            set,
            Ok(SetProp::HttpHeaderFields(ServerFields::new(fields)))
        );
        let shown = format!("{:?}", set.unwrap());
        assert!(
            shown.contains("Authorization") && !shown.contains("t1"),
            "{shown}"
        );
        assert_eq!(
            SetProp::parse("http-header-fields", &json!(["X-A: b, c"])),
            Ok(SetProp::HttpHeaderFields(ServerFields::new(vec![(
                "X-A".to_string(),
                "b, c".to_string()
            )])))
        );
        assert_eq!(
            SetProp::parse("http-header-fields", &json!("")),
            Ok(SetProp::HttpHeaderFields(ServerFields::default()))
        );
        for bad in [json!("no colon"), json!(5), json!(["bad name: x"])] {
            assert_eq!(SetProp::parse("http-header-fields", &bad), Err(ERR_PARAM));
        }
        // write-only: no property of blik's own to read back
        assert_eq!(
            Prop::parse("http-header-fields"),
            Prop::Other("http-header-fields".to_string())
        );
    }

    /// auditer b9a82a6d, 557ac5cd, a45a6f90, d89c958d (T-578): all of these went to libmpv as they came.
    #[test]
    fn a_login_and_a_file_reach_a_core_through_blik_alone() {
        let ask = |line: Value| {
            let args = line.as_array().unwrap().clone();
            let words: Vec<String> = args.iter().map(text_of).collect();
            (parse_command(&args), for_core(&words))
        };
        for set in ["set_property", "set", "set_property_string"] {
            let (parsed, core) = ask(json!([set, LOGIN, "A: t1"]));
            assert!(
                matches!(parsed, Ok(IpcCommand::Set(SetProp::HttpHeaderFields(_)))),
                "{set}"
            );
            assert!(core.is_err(), "{set}: never on to the core");
        }
        for (line, says) in [
            (
                json!(["set_property", "options/http-header-fields", "A: t1"]),
                "read back",
            ),
            (
                json!(["set", "file-local-options/http-header-fields", "A: t1"]),
                "read back",
            ),
            (
                json!(["set_property_string", "http-header-fields-append", "A: t1"]),
                "read back",
            ),
            (
                json!(["change-list", "http-header-fields", "append", "A: t1"]),
                "read back",
            ),
            (
                json!(["no-osd", "set", "http-header-fields", "A: t1"]),
                "read back",
            ),
            (json!(["show-text", "${http-header-fields}"]), "read back"),
            (
                json!(["expand-text", "${options/http-header-fields}"]),
                "read back",
            ),
            (
                json!(["cycle-values", "http-header-fields", "A: t1"]),
                "read back",
            ),
            (
                json!(["get_property", "http-header-fields"]),
                ERR_UNAVAILABLE,
            ),
            (
                json!(["get_property_string", "options/http-header-fields"]),
                ERR_UNAVAILABLE,
            ),
            (
                json!(["observe_property", 1, "http-header-fields"]),
                "read back",
            ),
        ] {
            let (parsed, core) = ask(line.clone());
            assert!(parsed.unwrap_err().contains(says), "{line}");
            assert!(core.unwrap_err().contains(says), "{line}");
        }
        for line in [
            json!(["loadfile", "/v/a.m3u", "insert-next"]),
            json!(["loadfile", "/v/a.m3u", "replace", -1, "start=5"]),
        ] {
            let (parsed, core) = ask(line.clone());
            assert!(
                parsed.unwrap_err().starts_with("invalid parameter: "),
                "{line}"
            );
            assert!(core.is_err(), "{line}");
        }
        for line in [
            json!(["raw", "loadfile", "/v/a.m3u"]),
            json!(["no-osd", "async", "loadlist", "/v/a.m3u"]),
            json!(["no-osd", "keybind", "x", "loadfile /v/a.m3u"]),
            json!(["define-section", "s", "x loadlist /v/a.m3u"]),
            // auditer 2d11a7aa (T-585): a name in two parts, put together by mpv
            json!(["expand-properties", "set", "${user-data/a}-fields", "A: t1"]),
            json!([
                "no-osd",
                "expand-properties",
                "expand-text",
                "$${user-data/a}}"
            ]),
            json!(["define-section", "s", "x set ${user-data/a} 1"]),
            json!(["define-section", "s", "x show-text a; set ${user-data/a} 1"]),
            json!([
                "define-section",
                "s",
                "x no-osd set ${user-data/a} show-text"
            ]),
            json!(["keybind", "x", "${user-data/a} /v/a.m3u"]),
            json!(["keybind", "x", "sub-add http://b/x.srt"]),
            // auditer 8c45b38f (T-591): mpv reads the letters behind these when the key is pressed
            json!(["keybind", "x", "\"\\x6coadfile\" /v/a.m3u"]),
            json!(["define-section", "s", "x \"\\u006coadfile\" /v/a.m3u"]),
            json!(["keybind", "x", "sub-add \"\\U00000068ttp:\\x2f/b/x.srt\""]),
            json!(["load-input-conf", "memory://x loadfile /v/a.m3u"]),
        ] {
            assert!(ask(line.clone()).1.is_err(), "{line}");
        }
        // what the media library organizer and blik's own tools send stays as it was
        for line in [
            json!(["set_property", "hwdec", "auto-copy"]),
            json!(["set_property", "prefetch-playlist", "yes"]),
            json!(["change-list", "script-opts", "append", "a-b=1"]),
            json!(["vf", "set", "scale=1:1"]),
            json!(["get_property", "volume"]),
            json!(["seek", 5, "relative+exact"]),
            json!(["set_property", "osd-msg1", "${time-pos}"]),
            json!(["show-text", "${time-pos}"]),
            json!([
                "define-section",
                "s",
                "x show-text \"at ${time-pos}\"\ny no-osd seek 5; show-text ${speed}"
            ]),
            json!(["keybind", "x", "show-text \"two\\nlines\""]),
            json!(["load-input-conf", "/home/me/keys.conf"]),
        ] {
            assert_eq!(ask(line.clone()).1, Ok(()), "{line}");
        }
        let words = |line: &str| -> Vec<String> { line.split(' ').map(String::from).collect() };
        let track = words("no-osd sub_add /v/a.srt select");
        assert_eq!(adds_track(&track), Some(("sub-add", &track[2..])));
        assert_eq!(adds_track(&words("sub-remove 1")), None);
        assert_eq!(
            parse_command(&[json!("set_property_string"), json!("pause"), json!("yes")]),
            Ok(IpcCommand::Set(SetProp::Pause(true)))
        );
        // a name of a file and a label may say anything
        assert!(parse_command(&[json!("loadfile"), json!("/v/http-header-fields.mp4")]).is_ok());
    }

    #[test]
    fn property_writes_follow_mpv_error_words() {
        assert_eq!(SetProp::parse("time-pos", &json!(1.0)), Err(ERR_NOT_FOUND));
        assert_eq!(
            SetProp::parse("playlist-count", &json!(3)),
            Err(ERR_UNAVAILABLE)
        );
        // T-158: the collage's indexes are read-only, and the name round-trips
        assert_eq!(
            SetProp::parse("blik-collage", &json!([1])),
            Err(ERR_UNAVAILABLE)
        );
        assert_eq!(Prop::parse("blik-collage"), Prop::Collage);
        assert_eq!(Prop::Collage.name(), "blik-collage");
        // T-219: the picks are read-only
        for name in ["blik-clip-pick", "blik-clip-picks"] {
            assert_eq!(SetProp::parse(name, &json!(1)), Err(ERR_UNAVAILABLE));
            assert_eq!(Prop::parse(name).name(), name);
        }
        assert_eq!(
            SetProp::parse("image-display-duration", &json!("inf")),
            Ok(SetProp::ImageDisplayDuration(None))
        );
        assert_eq!(
            SetProp::parse("image-display-duration", &json!(5)),
            Ok(SetProp::ImageDisplayDuration(Some(5.0)))
        );
        assert_eq!(
            SetProp::parse("image-display-duration", &json!("2.5")),
            Ok(SetProp::ImageDisplayDuration(Some(2.5)))
        );
        assert_eq!(
            SetProp::parse("image-display-duration", &json!(0)),
            Err(ERR_PARAM)
        );
        assert_eq!(
            SetProp::parse("force-media-title", &json!("keep 3/40: a.jpg")),
            Ok(SetProp::ForceMediaTitle("keep 3/40: a.jpg".into()))
        );
        // Observing an unknown name is fine (it stays null); time-pos is what the controller
        // observes.
        assert_eq!(
            cmd(r#"{"command":["observe_property",1,"time-pos"]}"#),
            Ok(IpcCommand::Observe {
                id: 1,
                prop: Prop::Other("time-pos".into())
            })
        );
    }

    #[test]
    fn replies_and_events_have_mpv_shapes() {
        let r: Value = serde_json::from_str(&reply(5, Ok(json!(2)))).unwrap();
        assert_eq!(r, json!({"request_id": 5, "error": "success", "data": 2}));
        let r: Value = serde_json::from_str(&reply(6, Err("invalid parameter".into()))).unwrap();
        assert_eq!(r, json!({"request_id": 6, "error": "invalid parameter"}));
        let e: Value = serde_json::from_str(&event_property(2, "playlist-pos", &json!(0))).unwrap();
        assert_eq!(
            e,
            json!({"event": "property-change", "id": 2, "name": "playlist-pos", "data": 0})
        );
        let e: Value = serde_json::from_str(&event_property(1, "time-pos", &Value::Null)).unwrap();
        assert_eq!(
            e,
            json!({"event": "property-change", "id": 1, "name": "time-pos"})
        );
        let e: Value = serde_json::from_str(&event_client_message(&[
            "ctl".into(),
            "rate".into(),
            "3".into(),
        ]))
        .unwrap();
        assert_eq!(
            e,
            json!({"event": "client-message", "args": ["ctl", "rate", "3"]})
        );
        assert_eq!(event_shutdown(), r#"{"event":"shutdown"}"#);
        // One line each: a newline inside would break the framing.
        assert!(!reply(1, Ok(json!("a\nb"))).contains('\n'));
    }

    #[test]
    fn mpv_key_names_map_onto_chords() {
        let plain = |k| KeyChord::plain(k);
        assert_eq!(mpv_key("1"), Ok(plain(Key::Char('1'))));
        assert_eq!(mpv_key("c"), Ok(plain(Key::Char('c'))));
        assert_eq!(mpv_key("Tab"), Ok(plain(Key::Tab)));
        assert_eq!(mpv_key("TAB"), Ok(plain(Key::Tab)));
        assert_eq!(mpv_key("ENTER"), Ok(plain(Key::Enter)));
        assert_eq!(mpv_key("BS"), Ok(plain(Key::Backspace)));
        assert_eq!(mpv_key("PGDWN"), Ok(plain(Key::PageDown)));
        assert_eq!(mpv_key("F5"), Ok(plain(Key::F(5))));
        let shift_b = KeyChord::new(
            Key::Char('b'),
            Mods {
                shift: true,
                ..Mods::NONE
            },
        );
        assert_eq!(mpv_key("B"), Ok(shift_b));
        assert_eq!(mpv_key("Shift+b"), Ok(shift_b));
        let ctrl_x = KeyChord::new(
            Key::Char('x'),
            Mods {
                ctrl: true,
                ..Mods::NONE
            },
        );
        assert_eq!(mpv_key("Ctrl+x"), Ok(ctrl_x));
        assert_eq!(mpv_key("+"), Ok(plain(Key::Plus)));
        assert!(mpv_key("").is_err());
        assert!(mpv_key("NOSUCHKEY").is_err());
        assert_eq!(mpv_key("-"), Ok(plain(Key::Minus)));
        for never in ["#", "SHARP", "@"] {
            assert!(mpv_key(never).is_err(), "{never} would never fire");
        }
    }

    #[test]
    fn ass_reduces_to_plain_text() {
        assert_eq!(
            ass_to_plain("{\\b1}Title{\\b0}\\N3 stars\\h{\\i1}x{\\i0}"),
            "Title\n3 stars x"
        );
        assert_eq!(ass_to_plain("a\\nb"), "a\nb");
        assert_eq!(
            ass_to_plain("back\\\\slash \\{brace\\}"),
            "back\\slash {brace}"
        );
        assert_eq!(ass_to_plain("{unclosed"), "");
        assert_eq!(ass_to_plain("trailing\\"), "trailing\\");
    }

    #[test]
    fn input_conf_words() {
        assert_eq!(
            split_words(r#"script-message ctl rate 1"#),
            vec![
                json!("script-message"),
                json!("ctl"),
                json!("rate"),
                json!("1")
            ]
        );
        assert_eq!(
            split_words(r#"show-text "a \"b\" c" 500"#),
            vec![json!("show-text"), json!("a \"b\" c"), json!("500")]
        );
        assert_eq!(split_words("  "), Vec::<Value>::new());
        // A keybind's command string parses through the same path as a JSON request.
        assert_eq!(
            parse_command(&split_words("set_property playlist-pos 2")),
            Ok(IpcCommand::Set(SetProp::PlaylistPos(2)))
        );
        assert_eq!(
            parse_command(&split_words("show-text hi")),
            Ok(IpcCommand::ShowText {
                text: "hi".into(),
                ms: 1000
            })
        );
        assert_eq!(
            parse_command(&split_words("script-message ctl info")),
            Ok(IpcCommand::ScriptMessage(vec!["ctl".into(), "info".into()]))
        );
    }

    #[test]
    fn tile_flags_round_trip_through_their_words() {
        let flags = TileFlags {
            headers: ServerFields::new(vec![
                ("Authorization".into(), "Bearer t2".into()),
                ("X-A".into(), "1".into()),
            ]),
            duration: Some(Some(5.0)),
            log_file: Some("/abs/tile 2.log".into()),
            view: true,
        };
        let mut words = flags.words();
        assert_eq!(words.last().map(String::as_str), Some("--"));
        words.push("/abs/a.png".to_string());
        assert_eq!(
            TileFlags::parse(&words),
            Ok((flags, vec!["/abs/a.png".to_string()]))
        );
        // no flags: no words at all, so a helper without them sends what 0.6.61 sent
        assert!(TileFlags::default().words().is_empty());
        let inf = TileFlags {
            duration: Some(None),
            ..TileFlags::default()
        };
        assert_eq!(inf.words(), vec!["--image-display-duration=inf", "--"]);
        // T-203: the log alone, and an empty one refused
        let log = TileFlags {
            log_file: Some("/l/t.log".into()),
            ..TileFlags::default()
        };
        assert_eq!(log.words(), vec!["--log-file=/l/t.log", "--"]);
        assert!(
            TileFlags::parse(&["--log-file=".to_string(), "a.mkv".to_string()])
                .unwrap_err()
                .contains("needs a PATH")
        );
        // T-208: a view tile, alone; a value refused
        let view = TileFlags {
            view: true,
            ..TileFlags::default()
        };
        assert_eq!(view.words(), vec!["--view", "--"]);
        assert!(
            TileFlags::parse(&["--view=yes".to_string(), "a.png".to_string()])
                .unwrap_err()
                .contains("takes no value")
        );
    }

    #[test]
    fn button_add_takes_id_place_icon_label_message_and_refuses_the_rest() {
        let words = |s: &[&str]| s.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let sent = words(&[
            "ctl-n",
            "tile",
            "U+E3D4",
            "New tile with this actor",
            "ctl new-tile",
        ]);
        assert_eq!(
            cmd(
                r#"{"command":["blik","button_add","ctl-n","tile","U+E3D4","New tile with this actor","ctl new-tile"]}"#
            ),
            Ok(IpcCommand::ButtonAdd(sent.clone()))
        );
        assert_eq!(
            CtlButton::parse(&sent),
            Ok(CtlButton {
                id: "ctl-n".into(),
                place: ButtonPlace::Tile,
                icon: '\u{e3d4}',
                label: "New tile with this actor".into(),
                message: vec!["ctl".into(), "new-tile".into()],
                keep: false,
                slow: None,
            })
        );
        // D-377: `keep` as a sixth word, on a tile button only
        let mut kept = sent.clone();
        kept.push("keep".into());
        assert!(CtlButton::parse(&kept).is_ok_and(|b| b.keep));
        let mut wrong = sent.clone();
        wrong.push("stay".into());
        assert!(CtlButton::parse(&wrong).is_err());
        assert!(CtlButton::parse(&words(&["b", "bar", "U+E316", "x", "ctl x", "keep"])).is_err());
        let mut seven = kept.clone();
        seven.push("keep".into());
        assert!(CtlButton::parse(&seven).is_err());
        assert_eq!(
            cmd(r#"{"command":["blik","button_remove","ctl-n"]}"#),
            Ok(IpcCommand::ButtonRemove("ctl-n".into()))
        );
        // T-402 (D-382): off / on, nothing else
        assert_eq!(
            cmd(r#"{"command":["blik","button_state","ctl-up","off"]}"#),
            Ok(IpcCommand::ButtonState {
                id: "ctl-up".into(),
                state: ButtonSet::Off
            })
        );
        assert_eq!(
            cmd(r#"{"command":["blik","button_state","ctl-up","on"]}"#),
            Ok(IpcCommand::ButtonState {
                id: "ctl-up".into(),
                state: ButtonSet::On
            })
        );
        for bad in [
            r#"{"command":["blik","button_state","ctl-up","grey"]}"#,
            r#"{"command":["blik","button_state","ctl-up"]}"#,
            r#"{"command":["blik","button_state","ctl-up","off","x"]}"#,
        ] {
            assert!(cmd(bad).is_err(), "{bad}");
        }
        // T-481 (D-404): lit / unlit beside off / on, each refusal with its reason after mpv's word
        assert_eq!(
            cmd(r#"{"command":["blik","button_state","ctl-up","lit"]}"#),
            Ok(IpcCommand::ButtonState {
                id: "ctl-up".into(),
                state: ButtonSet::Lit
            })
        );
        assert_eq!(
            cmd(r#"{"command":["blik","button_state","ctl-up","unlit"]}"#),
            Ok(IpcCommand::ButtonState {
                id: "ctl-up".into(),
                state: ButtonSet::Unlit
            })
        );
        assert_eq!(
            cmd(r#"{"command":["blik","button_state","ctl-up","grey"]}"#),
            Err("invalid parameter: button_state: 'grey' is not off, on, lit or unlit".into())
        );
    }

    #[test]
    fn button_add_takes_its_flags_in_any_order_each_once() {
        let words = |s: &[&str]| s.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        let base = ["ctl-n", "tile", "U+E3D4", "New tile", "ctl new-tile"];
        let with = |flags: &[&str]| {
            let mut w = words(&base);
            w.extend(words(flags));
            CtlButton::parse(&w)
        };
        let got = |flags: &[&str]| with(flags).map(|b| (b.keep, b.slow));
        assert_eq!(got(&[]), Ok((false, None)));
        assert_eq!(got(&["slow"]), Ok((false, Some(SLOW_DEFAULT))));
        assert_eq!(got(&["slow=3"]), Ok((false, Some(3))));
        assert_eq!(got(&["slow=120", "keep"]), Ok((true, Some(120))));
        assert_eq!(got(&["keep", "slow"]), Ok((true, Some(15))));
        assert_eq!(
            got(&["keep", "keep"]),
            Err("button_add: `keep` twice".into())
        );
        assert_eq!(
            got(&["slow", "slow=4"]),
            Err("button_add: `slow` twice".into())
        );
        for n in ["slow=0", "slow=121", "slow=x", "slow=", "slow=-1"] {
            assert_eq!(
                got(&[n]),
                Err(format!(
                    "button_add: slow=N takes 1 .. 120 seconds, got '{n}'"
                )),
            );
        }
        assert_eq!(
            got(&["stay"]),
            Err("button_add: a word after MESSAGE is keep, slow or slow=N, got 'stay'".into())
        );
        // a bar button rings too; it keeps every button without `keep`
        let bar = ["b", "bar", "U+E316", "x", "ctl x", "slow=5"];
        assert_eq!(CtlButton::parse(&words(&bar)).map(|b| b.slow), Ok(Some(5)));
        assert!(CtlButton::parse(&words(&["b", "bar", "U+E316", "x"])).is_err());
    }

    #[test]
    fn a_shown_event_carries_its_fields_and_reads_back() {
        let line = event_shown(2, "video", 1_000, 1_042);
        let v: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["event"], "blik-shown");
        assert_eq!(shown_of(&v), Some((2, "video".to_string(), 1_000, 1_042)));
        // other events and a short one are not it
        let other: Value = serde_json::from_str(&event_shutdown()).unwrap();
        assert_eq!(shown_of(&other), None);
        let short = json!({"event": "blik-shown", "index": 1, "kind": "video"});
        assert_eq!(shown_of(&short), None);
    }

    #[test]
    fn menu_open_takes_an_id_a_title_and_a_file() {
        assert_eq!(
            cmd(r#"{"command":["blik","menu_open","ctl-tag","Tags","/run/t.menu"]}"#),
            Ok(IpcCommand::MenuOpen {
                id: "ctl-tag".into(),
                title: "Tags".into(),
                path: "/run/t.menu".into()
            })
        );
        assert_eq!(
            cmd(r#"{"command":["blik","menu_open","ctl-tag","Tags"]}"#),
            Err("invalid parameter: menu_open: ID TITLE FILE, got 2 words".into())
        );
        assert_eq!(
            cmd(r#"{"command":["blik","menu_open","a b","Tags","/f"]}"#),
            Err("invalid parameter: menu_open: an ID is 1 .. 64 bytes, no spaces".into())
        );
    }

    #[test]
    fn button_done_takes_an_id_a_text_and_fail_last() {
        assert_eq!(
            cmd(r#"{"command":["blik","button_done","ctl-up","rating 4"]}"#),
            Ok(IpcCommand::ButtonDone {
                id: "ctl-up".into(),
                text: "rating 4".into(),
                fail: false
            })
        );
        assert_eq!(
            cmd(r#"{"command":["blik","button_done","ctl-n","no actor","fail"]}"#),
            Ok(IpcCommand::ButtonDone {
                id: "ctl-n".into(),
                text: "no actor".into(),
                fail: true
            })
        );
        let sixty = "x".repeat(60);
        let line = format!(r#"{{"command":["blik","button_done","a","{sixty}"]}}"#);
        assert!(cmd(&line).is_ok());
        let long = format!(r#"{{"command":["blik","button_done","a","{sixty}y"]}}"#);
        let cut = "invalid parameter: button_done: a text is 1 .. 60 characters on one line";
        assert_eq!(cmd(&long), Err(cut.into()));
        assert_eq!(
            cmd(r#"{"command":["blik","button_done","a",""]}"#),
            Err(cut.into())
        );
        assert_eq!(
            cmd(r#"{"command":["blik","button_done","a","two\nlines"]}"#),
            Err(cut.into())
        );
        assert_eq!(
            cmd(r#"{"command":["blik","button_done","a","t","warn"]}"#),
            Err("invalid parameter: button_done: a word after TEXT is `fail`, got 'warn'".into())
        );
        assert_eq!(
            cmd(r#"{"command":["blik","button_done","a","t","fail","x"]}"#),
            Err("invalid parameter: button_done: ID TEXT [fail], no more words".into())
        );
        assert!(cmd(r#"{"command":["blik","button_done","a"]}"#).is_err());
    }

    #[test]
    fn button_places_name_their_kind() {
        let words = |s: &[&str]| s.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        // D-373: the two kinds of tile, each drawn only on its kind
        for (word, place, video, picture) in [
            ("tile-video", ButtonPlace::TileVideo, true, false),
            ("tile-picture", ButtonPlace::TilePicture, false, true),
            ("tile", ButtonPlace::Tile, true, true),
            ("bar", ButtonPlace::Bar, false, false),
        ] {
            let b = CtlButton::parse(&words(&["m", word, "U+E316", "marker (c)", "ctl marker"]))
                .unwrap();
            assert_eq!(b.place, place);
            assert_eq!(b.place.name(), word);
            assert_eq!(
                (b.place.in_tile(true), b.place.in_tile(false)),
                (video, picture)
            );
        }
        let long = "x".repeat(MAX_LABEL + 1);
        let message = "m".repeat(MAX_MESSAGE + 1);
        for bad in [
            words(&["a", "side", "U+E3D4", "x", "m"]),
            words(&["a", "tile-audio", "U+E3D4", "x", "m"]),
            words(&["a", "bar", "U+0041", "x", "m"]),
            words(&["a", "bar", "E3D4", "x", "m"]),
            words(&["a", "bar", "U+E3D4", "", "m"]),
            words(&["a", "bar", "U+E3D4", "x", ""]),
            words(&["a b", "bar", "U+E3D4", "x", "m"]),
            words(&["a", "bar", "U+E3D4", "x"]),
            words(&["a", "bar", "U+E3D4", &long, "m"]),
            words(&["a", "bar", "U+E3D4", "x", &message]),
        ] {
            assert!(CtlButton::parse(&bad).is_err(), "{bad:?}");
        }
        // a blik command of its keymap is still one
        assert_eq!(
            cmd(r#"{"command":["blik","next"]}"#),
            Ok(IpcCommand::Blik(Command::Next))
        );
    }

    #[test]
    fn blik_tiles_order_is_the_windows_and_a_set_takes_a_list_of_paths() {
        assert!(Prop::parse("blik-tiles-order").is_window_own());
        assert_eq!(Prop::TilesOrder.name(), "blik-tiles-order");
        assert_eq!(
            cmd(r#"{"command":["set_property","blik-tiles-order",["/a.sock","/b.sock"]]}"#),
            Ok(IpcCommand::Set(SetProp::TilesOrder(vec![
                "/a.sock".into(),
                "/b.sock".into()
            ])))
        );
        assert!(cmd(r#"{"command":["set_property","blik-tiles-order","/a.sock"]}"#).is_err());
        assert!(cmd(r#"{"command":["set_property","blik-tiles-order",[1,2]]}"#).is_err());
    }

    /// T-572, T-573: numbers no timer can take, and ids that would act on the terminal they are printed to.
    #[test]
    fn odd_numbers_and_ids_are_refused() {
        for odd in [
            json!(1e300),
            json!("nan"),
            json!("1e39"),
            json!(-1),
            json!(90_000),
        ] {
            let got = SetProp::parse("image-display-duration", &odd);
            assert!(got.is_err(), "{odd}: {got:?}");
        }
        assert!(is_id("a-b.7"));
        for odd in ["", "a b", "a\u{1b}[2J", "a\u{202e}b", "a\u{7f}"] {
            assert!(!is_id(odd), "{odd:?}");
        }
    }
}
