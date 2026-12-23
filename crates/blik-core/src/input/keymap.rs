//! Which key does what: the default keys of every [`Mode`], the mpv key set, the mouse buttons, and what `[keys]` in the
//! config changes on top.

use super::command::Command;
use super::key::{Key, KeyChord, Mods};
use std::collections::HashMap;
use std::str::FromStr;

/// Input mode - which keymap table is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    Viewer,
    /// Thumbnail grid overview (v0.3).
    Grid,
    /// The folder-tree panel has the keyboard focus (v0.5). Not a view mode: the content stays in Viewer
    /// or Grid underneath; the front-end consults this table while the panel is focused.
    Tree,
    /// The compare view (T-051, D-136): its own keys first, then the viewer's.
    Compare,
    /// The collage (T-065, D-141): its own keys first, then the viewer's.
    Collage,
    /// A video is the current file (T-116, D-180): ONLY these keys stay blik's (its file actions);
    /// every other key goes to libmpv, whose own bindings (mpv's defaults, input.conf) act on it.
    Video,
    /// Video tiles (T-161, D-226): ONLY these keys stay blik's (the focus, fill, close); every other
    /// key goes to the focused tile's mpv.
    Tiles,
    // Command (palette) - reserved for later.
}

impl Mode {
    /// The `[keys.<name>]` table name.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Viewer => "viewer",
            Mode::Grid => "grid",
            Mode::Tree => "tree",
            Mode::Compare => "compare",
            Mode::Collage => "collage",
            Mode::Video => "video",
            Mode::Tiles => "tiles",
        }
    }
}

/// A built-in key profile, laid over the keymap after the config (`--keys=NAME`, T-080, D-154).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyProfile {
    /// mpv's keys for the same actions, for a list a controller opens: a key whose
    /// mpv action shows on a picture does it; a key mpv spends on video, audio or subtitles keeps
    /// blik's action.
    Mpv,
}

/// The `mpv` profile as config lines: (table, chord, command); "none" unbinds. `<` and `>` are the
/// typed characters (the front-end reads them from the text, any layout). mpv's Alt+arrows move the
/// picture the other way from blik's shift+arrows: Alt+Left moves it right.
const MPV_PROFILE: &[(Mode, &str, &str)] = &[
    (Mode::Viewer, ">", "next"),
    (Mode::Viewer, "enter", "next"),
    (Mode::Viewer, "<", "prev"),
    (Mode::Viewer, "shift+home", "first"),
    (Mode::Viewer, "shift+end", "last"),
    (Mode::Viewer, "f", "toggle_fullscreen"),
    (Mode::Viewer, "esc", "fullscreen_off"),
    (Mode::Viewer, "space", "toggle_play"),
    (Mode::Viewer, "shift+q", "quit"),
    (Mode::Viewer, "ctrl+w", "quit"),
    (Mode::Viewer, "alt+left", "pan_right"),
    (Mode::Viewer, "alt+right", "pan_left"),
    (Mode::Viewer, "alt+up", "pan_down"),
    (Mode::Viewer, "alt+down", "pan_up"),
    // mpv's Alt++: `+` comes with shift on most layouts, or alone from the keypad.
    (Mode::Viewer, "alt+plus", "zoom_in"),
    (Mode::Viewer, "alt+shift+plus", "zoom_in"),
    (Mode::Viewer, "alt+equals", "zoom_in"),
    (Mode::Viewer, "alt+shift+equals", "zoom_in"),
    (Mode::Viewer, "alt+minus", "zoom_out"),
    (Mode::Viewer, "alt+backspace", "fit"),
    // The grid: mpv's F8 (its playlist), and Shift+Enter since blik's own Enter is the grid (D-155).
    (Mode::Viewer, "f8", "toggle_grid"),
    (Mode::Viewer, "shift+enter", "toggle_grid"),
    (Mode::Viewer, "delete", "none"),
    (Mode::Grid, "esc", "fullscreen_off"),
    (Mode::Grid, "f8", "toggle_grid"),
    (Mode::Grid, "shift+enter", "toggle_grid"),
    (Mode::Grid, "delete", "none"),
    (Mode::Compare, "ctrl+d", "compare_link"),
    // On a video (T-195, D-247): the same rule, Esc never quits, Enter is the next file, Delete
    // reaches mpv (its on-screen controls' key); every other video key is mpv's already (D-180).
    (Mode::Video, "esc", "fullscreen_off"),
    (Mode::Video, "enter", "next"),
    (Mode::Video, "delete", "none"),
    // The grid on a video as on a picture (T-207, D-259): mpv's F8 and Shift+Enter.
    (Mode::Video, "f8", "toggle_grid"),
    (Mode::Video, "shift+enter", "toggle_grid"),
    // The tiles window: a config written before 0.6.74 still says `escape = "quit"` there.
    (Mode::Tiles, "esc", "fullscreen_off"),
];

impl KeyProfile {
    /// Every profile's name, for the usage line.
    pub const NAMES: [&'static str; 1] = ["mpv"];

    pub fn name(self) -> &'static str {
        match self {
            KeyProfile::Mpv => "mpv",
        }
    }

    pub(crate) fn entries(self) -> &'static [(Mode, &'static str, &'static str)] {
        match self {
            KeyProfile::Mpv => MPV_PROFILE,
        }
    }
}

impl FromStr for KeyProfile {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim() {
            "mpv" => Ok(KeyProfile::Mpv),
            other => Err(format!(
                "unknown key profile '{other}' (profiles: {})",
                KeyProfile::NAMES.join(", ")
            )),
        }
    }
}

/// mpv's own keys on a video as blik hands them over (D-180's list; T-128, D-245): (keys in config
/// spelling, what mpv's defaults do with them). The help lists the keys blik does not take.
pub const MPV_VIDEO_KEYS: [(&[&str], &str); 10] = [
    (&["left", "right"], "seek 5 s back / ahead"),
    (
        &["shift+left", "shift+right"],
        "seek 1 s back / ahead, exact",
    ),
    (&["down", "up"], "seek 1 min back / ahead"),
    (&["home"], "back to the start"),
    (&["space", "p"], "pause"),
    (&["m"], "mute"),
    (&["9", "0"], "volume down / up"),
    (&[",", "."], "one frame back / ahead"),
    (&["[", "]"], "slower / faster"),
    (&["l"], "A-B loop: set A, set B, clear"),
];

/// The pointer on a video goes to mpv as well (D-180): (what, what mpv's defaults do). mpv 0.42 binds
/// the right click to its context menu (0.41: pause); `--keys=mpv` keeps the pause (D-337). Under blik's
/// strip (`blik_strip`) the right click is blik's menu (T-507).
pub fn video_pointer(blik_strip: bool) -> [(&'static str, &'static str); 2] {
    let menu = if blik_strip {
        "a menu (with --keys=mpv: pause, ctrl + right click the menu)"
    } else {
        "mpv's menu (pause with --keys=mpv)"
    };
    [("right click", menu), ("wheel", "volume")]
}

/// The mouse buttons blik reads, toolkit-free (D-337).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// What a click on a picture does (D-337). Normal mode: middle = fit; with `[mouse]
/// click_navigates`, left = next and right = prev. `--keys=mpv` (the controller's mode): right
/// always pauses the slideshow (what space does there) and middle is the previous picture, since
/// right is taken.
pub fn picture_click(
    profile: Option<KeyProfile>,
    navigates: bool,
    button: MouseButton,
) -> Option<Command> {
    let mpv = profile == Some(KeyProfile::Mpv);
    match button {
        MouseButton::Left if navigates => Some(Command::Next),
        MouseButton::Right if mpv => Some(Command::TogglePlay),
        MouseButton::Right if navigates => Some(Command::Prev),
        MouseButton::Middle if mpv && navigates => Some(Command::Prev),
        MouseButton::Middle => Some(Command::Fit),
        _ => None,
    }
}

/// Whether a press on a video is blik's pause instead of mpv's own button (D-337): under
/// `--keys=mpv` the right click is `cycle pause`, mpv 0.41's binding (0.42 opens its context menu
/// there); every other button, and every button in normal mode, goes to mpv as it is.
pub fn video_click_pauses(profile: Option<KeyProfile>, button: MouseButton) -> bool {
    profile == Some(KeyProfile::Mpv) && button == MouseButton::Right
}

/// Key-chord -> command tables, one per mode. Built from `defaults()` then overridden/extended by config.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Keymap {
    viewer: HashMap<KeyChord, Command>,
    grid: HashMap<KeyChord, Command>,
    tree: HashMap<KeyChord, Command>,
    /// Only the compare view's own keys; every other key falls through to `viewer` (D-136).
    compare: HashMap<KeyChord, Command>,
    /// Only the collage's own keys; every other key falls through to `viewer` (D-141).
    collage: HashMap<KeyChord, Command>,
    /// blik's keys on a video (D-180); no fall-through: the rest is mpv's.
    video: HashMap<KeyChord, Command>,
    /// blik's keys over video tiles (D-226); no fall-through: the rest is the focused tile's mpv.
    tiles: HashMap<KeyChord, Command>,
    /// The profile laid over the tables (`--keys=NAME`), for what the mouse does (D-337).
    profile: Option<KeyProfile>,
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
        let c = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                },
            )
        };
        let cs = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let a = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    ..Mods::NONE
                },
            )
        };
        let as_ = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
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
            (p(Space), ScrollPageDown),
            (p(PageDown), ScrollPageDown),
            (p(PageUp), ScrollPageUp),
            (p(Left), Prev),
            (p(Char('h')), Prev),
            (p(Char('k')), Prev),
            (p(Backspace), Prev),
            // mpv's playlist keys, the same on pictures and videos (D-185): hold > through a folder
            (p(Char('<')), Prev),
            (p(Char('>')), Next),
            (p(Home), ScrollTop),
            (p(Char('g')), First),
            (p(End), ScrollBottom),
            (s(Char('g')), Last),
            // zoom
            (p(Plus), ZoomIn),
            (p(Equals), ZoomIn),
            (p(Minus), ZoomOut),
            // view reset + scale-mode cycle (0 / shift+0). The four exact modes (scale_actual/fill/width/
            // height) stay config-bindable but are off the digit row - the digits are cull target slots.
            (p(Char('f')), Fit),
            (p(Char('0')), ScaleCycleNext),
            (s(Char('0')), ScaleCyclePrev),
            // rotate (view only)
            (p(Char('r')), RotateCW),
            (s(Char('r')), RotateCCW),
            // write-back (v0.6): alt = "act on the file". alt+r / alt+shift+r rotate ON DISK,
            // alt+h / alt+v flip ON DISK (h/l alone stay navigation), alt+c crops (viewer only -
            // the crop needs the full-size view; `c` alone stays the cull arm toggle).
            (a(Char('r')), WriteRotateCW),
            (as_(Char('r')), WriteRotateCCW),
            (a(Char('h')), WriteFlipHorizontal),
            (a(Char('v')), WriteFlipVertical),
            (a(Char('c')), Crop),
            // batch exports (v0.7): copies into [batch] export_dir, originals untouched
            (a(Char('s')), Shrink),
            (as_(Char('s')), ShrinkPrompt),
            (a(Char('x')), Convert),
            // animation + info + slideshow
            (p(Char('p')), TogglePlay),
            (p(Char(',')), FramePrev),
            (p(Char('.')), FrameNext),
            (p(Char('i')), ToggleInfo),
            // a LUT preview over the picture (T-093): shift+l, l being next
            (s(Char('l')), LutNext),
            // focus peaking + clipping (T-092): shift+f, f being fit
            (s(Char('f')), PeakingToggle),
            // the loupe (T-461): shift+z, z being the compare view's same pixel
            (s(Char('z')), Loupe),
            (p(Char('s')), ToggleSlideshow),
            // slideshow speed and order (D-141): mpv's `[` / `]`
            (p(Char('[')), SlideshowSlower),
            (p(Char(']')), SlideshowFaster),
            (s(Char('s')), SlideshowShuffle),
            // collage (T-065, D-141): w for wall; its own keys are in the collage table below
            (p(Char('w')), CollageToggle),
            // video tiles (T-161, D-226): the videos as tiles, each its own mpv
            (s(Char('w')), TilesToggle),
            // compare view (T-051, D-136): d as in `vim -d`; its own keys are in the compare table below
            (p(Char('d')), CompareToggle),
            (p(Char('n')), ToggleFilter),
            (p(F(11)), ToggleFullscreen),
            // the menu bar in the `toolbar` chrome mode (T-062, D-124)
            (p(F(10)), MenuBar),
            (c(Char('c')), CopyImage),
            // the file dialogs (T-079, D-145)
            (c(Char('o')), OpenFile),
            (cs(Char('o')), OpenFolder),
            (c(Char('s')), SaveCopy),
            (
                KeyChord::new(
                    Char('c'),
                    Mods {
                        ctrl: true,
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                CopyPath,
            ),
            // pan
            (s(Left), PanLeft),
            (s(Right), PanRight),
            (s(Up), PanUp),
            (s(Down), PanDown),
            // cull (v0.2): Delete trashes, Shift+Delete permanently deletes, u undoes. The digit-row
            // move/copy binds (1..9 move, shift+1..9 copy) are added by the loop below.
            (p(Delete), Trash),
            (s(Delete), DeletePermanent),
            (p(Char('u')), Undo),
            (s(Char('u')), Redo),
            (p(Char('m')), MarkToggle),
            (s(Char('m')), MarkClear),
            // T-329 (D-341 R1): a range from the last marked picture, the list's marks inverted
            (as_(Char('m')), MarkRange),
            (cs(Char('m')), MarkInvert),
            // T-463 (D-424): the marks of this burst swapped
            (c(Char('g')), BurstSwapMarks),
            // T-164 (D-253): sort by sharpness, mark below the shown picture
            (s(Char('o')), SortNext),
            // T-328 (D-341 R5): time group to time group; on a video ctrl+arrows stay mpv's
            (c(Right), GroupNext),
            (c(Left), GroupPrev),
            (a(Char('m')), MarkBelow),
            // T-101 (D-271): keep the sharpest of each near-duplicate group, mark the rest
            (a(Char('d')), MarkDupesKeepSharpest),
            // T-200 (D-279): filter by rating, label, screenshots; T-227 (D-281): rename
            (c(Char('f')), FilterBar),
            (a(Char('f')), FilterStars),
            (p(F(2)), RenameMarked),
            // T-459: the shown picture from the disk again
            (p(F(5)), Reload),
            // cull safety: `c` arms/disarms the 1-9 move/copy keys (locked by default, see [cull] config)
            (p(Char('c')), ToggleCullArm),
            // grid overview toggle (Enter); Shift+Enter too, the mpv profile's key (T-207, D-259)
            (p(Enter), ToggleGrid),
            (s(Enter), ToggleGrid),
            // folder tree (v0.5): t shows the panel and focuses it, Tab hops focus, ctrl+r = recent dirs
            // (`r` is rotate here)
            (p(Char('t')), ToggleTree),
            (p(Tab), TreeHop),
            (c(Char('r')), Recent),
            // a comic book opened from its folder (T-182, D-237): alt+Up goes back to it there
            (a(Up), LeaveBook),
            // two-page spreads (T-180, D-241): b on / off, shift+b shifts the pairing by a page
            (p(Char('b')), SpreadToggle),
            (s(Char('b')), SpreadShift),
            // right to left (T-181, D-242): alt+b flips the reading order for the session
            (a(Char('b')), ReadingOrder),
            // open with (T-021, D-089): o = the chooser, e = [open_with] entry 1 (the editor)
            (p(Char('o')), OpenWithMenu),
            (p(Char('e')), OpenWith(1)),
            // key help (T-028): `?` (some layouts send shift+/), F1
            (p(Char('?')), Help),
            (s(Char('/')), Help),
            (p(F(1)), Help),
            // the command palette (T-332, D-330)
            (p(Char(':')), Palette),
            (c(Char('p')), Palette),
            // quit
            (p(Char('q')), Quit),
            (p(Esc), Quit),
        ];
        let mut viewer = HashMap::new();
        for (chord, cmd) in binds {
            viewer.insert(*chord, *cmd);
        }
        // Digit row: N moves the current/marked to target slot N; shift+N copies (slots 1..=9).
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            viewer.insert(KeyChord::plain(Key::Char(c)), Command::MoveToTarget(n));
            viewer.insert(
                KeyChord::new(
                    Key::Char(c),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                Command::CopyToTarget(n),
            );
        }
        // Grid overview keymap (v0.3): the grid cursor IS the playlist cursor. Enter returns to the viewer
        // at the selected cell; left/right (h/l) step one cell, up/down (k/j) one row, PageUp/PageDown a
        // page. Cull keys mirror the viewer - they act on the marked-or-current set, same as in the viewer.
        let grid_binds: &[(KeyChord, Command)] = &[
            (p(Enter), ToggleGrid),
            (s(Enter), ToggleGrid),
            // video tiles (T-161, D-226): the marked videos, else the videos from the cursor on
            (s(Char('w')), TilesToggle),
            // cell + row + page nav
            (p(Right), Next),
            (p(Char('l')), Next),
            (p(Left), Prev),
            (p(Char('h')), Prev),
            (p(Up), GridUp),
            (p(Char('k')), GridUp),
            (p(Down), GridDown),
            (p(Char('j')), GridDown),
            (p(PageUp), GridPageUp),
            (p(PageDown), GridPageDown),
            // the cells' size (T-307, D-324): + / = larger, - smaller; ctrl+wheel and a pinch too
            (p(Plus), GridLarger),
            (p(Equals), GridLarger),
            (p(Minus), GridSmaller),
            // T-514 (D-422): the names under the pictures
            (s(Char('n')), GridNames),
            // T-463 (D-424): every burst in one cell
            (a(Char('g')), BurstFold),
            (p(Home), First),
            (p(Char('g')), First),
            (p(End), Last),
            (s(Char('g')), Last),
            (p(Char('s')), ToggleSlideshow),
            (p(F(11)), ToggleFullscreen),
            // the menu bar in the `toolbar` chrome mode (T-062, D-124)
            (p(F(10)), MenuBar),
            (c(Char('c')), CopyImage),
            // the file dialogs (T-079, D-145)
            (c(Char('o')), OpenFile),
            (cs(Char('o')), OpenFolder),
            (c(Char('s')), SaveCopy),
            (
                KeyChord::new(
                    Char('c'),
                    Mods {
                        ctrl: true,
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                CopyPath,
            ),
            // write-back on the cursor image (v0.6)
            (a(Char('r')), WriteRotateCW),
            (as_(Char('r')), WriteRotateCCW),
            (a(Char('h')), WriteFlipHorizontal),
            (a(Char('v')), WriteFlipVertical),
            // batch exports (v0.7) of the marked-or-current set
            (a(Char('s')), Shrink),
            (as_(Char('s')), ShrinkPrompt),
            (a(Char('x')), Convert),
            // cull from the grid (marked-or-current set)
            (p(Delete), Trash),
            (s(Delete), DeletePermanent),
            (p(Char('u')), Undo),
            (s(Char('u')), Redo),
            (p(Char('m')), MarkToggle),
            (s(Char('m')), MarkClear),
            // T-329 (D-341 R1): a range from the last marked picture, the list's marks inverted
            (as_(Char('m')), MarkRange),
            (cs(Char('m')), MarkInvert),
            // T-463 (D-424): the marks of this burst swapped
            (c(Char('g')), BurstSwapMarks),
            // T-164 (D-253): sort by sharpness, mark below the shown picture
            (s(Char('o')), SortNext),
            // T-328 (D-341 R5): time group to time group; on a video ctrl+arrows stay mpv's
            (c(Right), GroupNext),
            (c(Left), GroupPrev),
            (a(Char('m')), MarkBelow),
            // T-101 (D-271): keep the sharpest of each near-duplicate group, mark the rest
            (a(Char('d')), MarkDupesKeepSharpest),
            // T-200 (D-279): filter by rating, label, screenshots; T-227 (D-281): rename
            (c(Char('f')), FilterBar),
            (a(Char('f')), FilterStars),
            (p(F(2)), RenameMarked),
            // T-459: the shown picture from the disk again
            (p(F(5)), Reload),
            (p(Char('c')), ToggleCullArm),
            // folder tree (v0.5)
            // T-106 (D-282): the selected picture's panel, as [info] shows says
            (p(Char('i')), ToggleInfo),
            (p(Char('t')), ToggleTree),
            (p(Tab), TreeHop),
            (c(Char('r')), Recent),
            // a comic book opened from its folder (T-182, D-237): alt+Up goes back to it there
            (a(Up), LeaveBook),
            // open with (T-021, D-089): o = the chooser, e = [open_with] entry 1 (the editor)
            (p(Char('o')), OpenWithMenu),
            (p(Char('e')), OpenWith(1)),
            // key help (T-028): `?` (some layouts send shift+/), F1
            (p(Char('?')), Help),
            (s(Char('/')), Help),
            (p(F(1)), Help),
            // the command palette (T-332, D-330)
            (p(Char(':')), Palette),
            (c(Char('p')), Palette),
            // quit
            (p(Char('q')), Quit),
            (p(Esc), Quit),
        ];
        let mut grid = HashMap::new();
        for (chord, cmd) in grid_binds {
            grid.insert(*chord, *cmd);
        }
        // Digit row in the grid too: N moves the current/marked into slot N; shift+N copies (slots 1..=9).
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            grid.insert(KeyChord::plain(Key::Char(c)), Command::MoveToTarget(n));
            grid.insert(
                KeyChord::new(
                    Key::Char(c),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    },
                ),
                Command::CopyToTarget(n),
            );
        }
        // Folder-tree keymap (v0.5, DESIGN sec 5 "Folder TREE"): live only while the panel has the focus.
        // vim-style + arrows for the cursor, l/h expand-or-child / collapse-or-parent, Enter loads the
        // folder, DIGITS SET TARGET N (never cull - the split the spike proved), n new folder, `.` hidden
        // dirs, c counts, Tab / Escape hop back to the content, t hides the panel, q quits.
        let tree_binds: &[(KeyChord, Command)] = &[
            (p(Down), TreeDown),
            (p(Char('j')), TreeDown),
            (p(Up), TreeUp),
            (p(Char('k')), TreeUp),
            (p(Right), TreeExpand),
            (p(Char('l')), TreeExpand),
            (p(Left), TreeCollapse),
            (p(Char('h')), TreeCollapse),
            (p(PageUp), TreePageUp),
            (p(PageDown), TreePageDown),
            (p(Home), TreeHome),
            (p(Char('g')), TreeHome),
            (p(End), TreeEnd),
            (s(Char('g')), TreeEnd),
            (p(Space), TreeToggleExpand),
            (p(Enter), TreeOpen),
            (s(Enter), TreeOpenRecursive),
            (p(Char('n')), TreeNewFolder),
            (p(Char('.')), TreeToggleHidden),
            (p(Char('c')), TreeToggleCounts),
            (p(Char('r')), Recent),
            (c(Char('r')), Recent),
            (p(Tab), TreeHop),
            (p(Esc), TreeHop),
            (p(Char('t')), ToggleTree),
            (p(F(10)), MenuBar),
            // key help (T-028): `?` (some layouts send shift+/), F1
            (p(Char('?')), Help),
            (s(Char('/')), Help),
            (p(F(1)), Help),
            // the command palette (T-332, D-330)
            (p(Char(':')), Palette),
            (c(Char('p')), Palette),
            (p(Char('q')), Quit),
        ];
        let mut tree = HashMap::new();
        for (chord, cmd) in tree_binds {
            tree.insert(*chord, *cmd);
        }
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            tree.insert(KeyChord::plain(Key::Char(c)), Command::SetTarget(n));
        }
        // Compare view (T-051, D-136): these over the viewer's keys; Esc closes compare instead of quitting.
        let compare_binds: &[(KeyChord, Command)] = &[
            (p(Char('d')), CompareToggle),
            (p(Esc), CompareToggle),
            (p(Char('x')), CompareSwap),
            (s(Char('x')), ComparePromote),
            (p(Char('b')), CompareBlink),
            (p(Char('v')), CompareFlip),
            (s(Char('d')), CompareLink),
            (p(Char('z')), CompareLinkMode),
            (p(Char('a')), ComparePin),
            (s(Char('a')), CompareUnpin),
            (c(Tab), CompareNextPane),
        ];
        let compare = compare_binds.iter().copied().collect();
        // Collage (T-065, D-141): these over the viewer's keys; Esc closes the collage.
        let collage_binds: &[(KeyChord, Command)] = &[
            (p(Char('w')), CollageToggle),
            (p(Esc), CollageToggle),
            (p(Left), CollageLeft),
            (p(Char('h')), CollageLeft),
            (p(Right), CollageRight),
            (p(Char('l')), CollageRight),
            (p(Up), CollageUp),
            (p(Char('k')), CollageUp),
            (p(Down), CollageDown),
            (p(Char('j')), CollageDown),
            (p(Space), CollagePageNext),
            (p(Backspace), CollagePagePrev),
            (p(Plus), CollageMore),
            (p(Equals), CollageMore),
            (p(Minus), CollageFewer),
            (p(Char('v')), CollageLayout),
            (p(Char('r')), CollageSlideshowMode),
            (p(Enter), CollageOpen),
        ];
        let collage = collage_binds.iter().copied().collect();
        // A video (T-116, D-180): blik keeps its file actions, mpv gets every other key. m is mpv's
        // mute, so the mark moves to ctrl+m; the digits move / copy only while the cull is armed (the
        // front-end hands them to mpv otherwise).
        let ctrl = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                },
            )
        };
        let ctrl_shift = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let mut video: HashMap<KeyChord, Command> = [
            (p(Char('<')), Prev),
            (p(Char('>')), Next),
            (p(Delete), Trash),
            (s(Delete), DeletePermanent),
            (p(Char('u')), Undo),
            (s(Char('u')), Redo),
            (ctrl(Char('m')), MarkToggle),
            (a(Char('x')), VideoTools),
            // D-274: i is blik's info on a video as on a picture, shift+i mpv's stats page (its I)
            (p(Char('i')), ToggleInfo),
            (s(Char('i')), VideoStats),
            (p(Char('c')), ToggleCullArm),
            (p(Enter), ToggleGrid),
            (s(Enter), ToggleGrid),
            (p(Char('t')), ToggleTree),
            (p(Tab), TreeHop),
            // the collage from a video too (D-264): mpv's w (panscan -0.1) is given up, W stays mpv's
            (p(Char('w')), CollageToggle),
            (p(F(10)), MenuBar),
            (p(F(11)), ToggleFullscreen),
            (p(Char('?')), Help),
            (p(F(1)), Help),
            // the palette on `:` only: ctrl+p stays mpv's menu (D-330)
            (p(Char(':')), Palette),
            (ctrl(Char('o')), OpenFile),
            (ctrl_shift(Char('o')), OpenFolder),
            (p(Char('q')), Quit),
            (p(Esc), Quit),
        ]
        .into_iter()
        .collect();
        for n in 1..=9u8 {
            let c = char::from_digit(n as u32, 10).expect("1..=9 is a decimal digit");
            video.insert(KeyChord::plain(Key::Char(c)), Command::MoveToTarget(n));
            video.insert(s(Key::Char(c)), Command::CopyToTarget(n));
        }
        // Video tiles (T-161, D-226): the focus, fill and close stay blik's, mpv gets every other key
        // of the focused tile. q closes one tile as q closes an mpv window.
        let tiles: HashMap<KeyChord, Command> = [
            (p(Tab), TileNext),
            (s(Tab), TilePrev),
            // a controller may bind Tab on a tile (its info panel); mpv 0.41 binds no Ctrl+Tab (D-277)
            (c(Tab), TileNext),
            (cs(Tab), TilePrev),
            (a(Left), TileLeft),
            (a(Right), TileRight),
            (a(Up), TileUp),
            (a(Down), TileDown),
            (a(Enter), TileFill),
            (p(Char('q')), TileClose),
            // mpv 0.41 binds no Alt+l (D-229)
            (a(Char('l')), TilesLayout),
            // the tiles' order (T-225, D-275): mpv 0.41 binds no Alt+b and no Alt+Shift+arrows
            (a(Char('b')), TileBig),
            (as_(Left), TileMoveLeft),
            (as_(Right), TileMoveRight),
            (as_(Up), TileMoveUp),
            (as_(Down), TileMoveDown),
            // the size (T-226, D-276): mpv 0.41 binds no Alt+[ and no Alt+]
            (a(Char(']')), TileGrow),
            (a(Char('[')), TileShrink),
            // the bar's buttons (T-364, D-363): mpv 0.42 binds no Alt+p and no Alt+a
            (a(Char('p')), TilesPauseAll),
            (a(Char('a')), TilesSound),
            // the reorder mode (T-365, D-363): mpv 0.42 binds no Alt+o
            (a(Char('o')), TilesReorder),
            // close every tile (T-388, D-375): mpv 0.42 binds no Alt+q
            (a(Char('q')), TilesCloseAll),
            // clip screens (T-216, D-291): only while screens are open; else mpv's PGDWN / PGUP
            (p(PageDown), ClipScreenNext),
            (p(PageUp), ClipScreenPrev),
            // the pick (T-219): only while screens are open; mpv 0.41 binds neither y nor =
            (p(Char('y')), ClipPick),
            (p(Equals), ClipPickSame),
            (s(Char('w')), TilesToggle),
            // a tile's info as a single video's (T-231, D-278): i blik's panel, shift+i mpv's stats
            (p(Char('i')), ToggleInfo),
            (s(Char('i')), VideoStats),
            (p(F(10)), MenuBar),
            (p(F(11)), ToggleFullscreen),
            (p(Char('?')), Help),
            (p(F(1)), Help),
            // the palette on `:` only: ctrl+p stays the tile's mpv menu (D-330)
            (p(Char(':')), Palette),
            // Esc never quits the tiles window, with either key set (T-207, D-259): it leaves a
            // filled tile, else fullscreen, else nothing; q closes one tile at a time.
            (p(Esc), FullscreenOff),
        ]
        .into_iter()
        .collect();
        Keymap {
            viewer,
            grid,
            tree,
            compare,
            collage,
            video,
            tiles,
            profile: None,
        }
    }

    fn table_mut(&mut self, mode: Mode) -> &mut HashMap<KeyChord, Command> {
        match mode {
            Mode::Viewer => &mut self.viewer,
            Mode::Grid => &mut self.grid,
            Mode::Tree => &mut self.tree,
            Mode::Compare => &mut self.compare,
            Mode::Collage => &mut self.collage,
            Mode::Video => &mut self.video,
            Mode::Tiles => &mut self.tiles,
        }
    }

    /// The command bound to `chord` in `mode`, if any. `+` is typed with shift on a US keyboard and
    /// without it on others or on the keypad, so shift and `+` with no binding of its own is `+`.
    pub fn lookup(&self, mode: Mode, chord: &KeyChord) -> Option<Command> {
        self.bound(mode, chord).or_else(|| {
            let mut plain = *chord;
            plain.mods.shift = false;
            (chord.key == Key::Plus && chord.mods.shift)
                .then(|| self.bound(mode, &plain))
                .flatten()
        })
    }

    fn bound(&self, mode: Mode, chord: &KeyChord) -> Option<Command> {
        match mode {
            Mode::Viewer => self.viewer.get(chord).copied(),
            Mode::Grid => self.grid.get(chord).copied(),
            Mode::Tree => self.tree.get(chord).copied(),
            Mode::Compare => self
                .compare
                .get(chord)
                .or_else(|| self.viewer.get(chord))
                .copied(),
            Mode::Collage => self
                .collage
                .get(chord)
                .or_else(|| self.viewer.get(chord))
                .copied(),
            Mode::Video => self.video.get(chord).copied(),
            Mode::Tiles => self.tiles.get(chord).copied(),
        }
    }

    /// Every live binding of `mode` - defaults with the config applied - as (chord in config spelling,
    /// command), ordered by [`Command::GROUPS`], then command name, then chord: the help overlay's
    /// rows (T-028).
    pub fn bindings(&self, mode: Mode) -> Vec<(String, Command)> {
        let table = match mode {
            Mode::Viewer | Mode::Compare | Mode::Collage => &self.viewer,
            Mode::Grid => &self.grid,
            Mode::Tree => &self.tree,
            Mode::Video => &self.video,
            Mode::Tiles => &self.tiles,
        };
        // Compare and the collage: their own keys, then the viewer's they do not cover.
        let own = match mode {
            Mode::Compare => Some(&self.compare),
            Mode::Collage => Some(&self.collage),
            _ => None,
        };
        let mut out: Vec<(String, Command)> = table
            .iter()
            .filter(|(chord, _)| own.is_none_or(|o| !o.contains_key(chord)))
            .map(|(chord, cmd)| (chord.config_name(), *cmd))
            .collect();
        if let Some(o) = own {
            out.extend(o.iter().map(|(chord, cmd)| (chord.config_name(), *cmd)));
        }
        let rank = |c: Command| Command::GROUPS.iter().position(|g| *g == c.group());
        out.sort_by(|a, b| {
            (rank(a.1), a.1.name(), a.0.len(), &a.0).cmp(&(rank(b.1), b.1.name(), b.0.len(), &b.0))
        });
        out
    }

    /// Whether blik takes `chord` on a video itself (D-180): a `[keys.video]` binding does, a digit's
    /// cull target only while the cull is armed; every other key goes to mpv.
    pub fn video_takes(&self, chord: &KeyChord, cull_armed: bool) -> bool {
        match self.lookup(Mode::Video, chord) {
            Some(Command::MoveToTarget(_) | Command::CopyToTarget(_)) => cull_armed,
            Some(_) => true,
            None => false,
        }
    }

    /// A collage cell's video shown full size (T-209, D-262): the collage's way back to its page and
    /// its way out (`collage_open`, `collage` in `[keys.collage]`) come before `[keys.video]`, where
    /// Enter opens the grid and Esc quits; every other key goes to the video as
    /// [`Keymap::video_takes`] says.
    pub fn collage_video_takes(&self, chord: &KeyChord) -> Option<Command> {
        self.collage
            .get(chord)
            .copied()
            .filter(|c| matches!(c, Command::CollageOpen | Command::CollageToggle))
    }

    /// The help's video section (T-128, D-245): each row of [`MPV_VIDEO_KEYS`] with the keys of it
    /// that reach mpv (the ones blik does not take, [`Keymap::video_takes`]); a row left with no key
    /// is dropped.
    pub fn mpv_video_keys(&self, cull_armed: bool) -> Vec<(Vec<&'static str>, &'static str)> {
        MPV_VIDEO_KEYS
            .iter()
            .filter_map(|(keys, what)| {
                let free: Vec<&'static str> = keys
                    .iter()
                    .copied()
                    .filter(|k| {
                        let chord: KeyChord = k.parse().expect("MPV_VIDEO_KEYS spells chords");
                        !self.video_takes(&chord, cull_armed)
                    })
                    .collect();
                (!free.is_empty()).then_some((free, *what))
            })
            .collect()
    }

    /// Bind (or rebind) a chord.
    pub fn bind(&mut self, mode: Mode, chord: KeyChord, cmd: Command) {
        self.table_mut(mode).insert(chord, cmd);
    }

    /// Remove a binding (config command "none"/"unbind" disables a default).
    pub fn unbind(&mut self, mode: Mode, chord: &KeyChord) {
        self.table_mut(mode).remove(chord);
    }

    /// Apply `(chord_string, command_string)` config entries in order, overriding/extending the mode (a
    /// later entry for the same key wins). Returns a warning per entry that failed to parse (bad key or
    /// command - skipped, never fatal), per pair of spellings that name the SAME key (`esc` and `escape`,
    /// `L` and `l` - the later one silently won before), and per `super+` chord (no front-end delivers the
    /// Super modifier today, so such a bind never fires).
    pub fn apply_table(&mut self, mode: Mode, entries: &[(String, String)]) -> Vec<String> {
        let mode_name = mode.name();
        let mut warnings = Vec::new();
        let mut seen: HashMap<KeyChord, &str> = HashMap::new();
        for (k, c) in entries {
            let chord = match k.parse::<KeyChord>() {
                Ok(ch) => ch,
                Err(e) => {
                    warnings.push(format!("[keys.{mode_name}] {e}"));
                    continue;
                }
            };
            if let Some(earlier) = seen.insert(chord, k.as_str()) {
                warnings.push(format!(
                    "[keys.{mode_name}] '{k}' is the same key as '{earlier}' above - the later line wins"
                ));
            }
            if chord.mods.super_ {
                warnings.push(format!(
                    "[keys.{mode_name}] '{k}': the super modifier is not delivered by the egui front-end, so this bind never fires"
                ));
            }
            let cmd_str = c.trim();
            if cmd_str == "none" || cmd_str == "unbind" {
                self.unbind(mode, &chord);
                continue;
            }
            match cmd_str.parse::<Command>() {
                Ok(cmd) => self.bind(mode, chord, cmd),
                Err(e) => warnings.push(format!("[keys.{mode_name}] '{k}': {e}")),
            }
        }
        warnings
    }

    /// The key profile laid over this keymap, if any (`--keys=NAME`).
    pub fn profile(&self) -> Option<KeyProfile> {
        self.profile
    }

    /// Lay a key profile over the keymap (T-080, D-154): after the config's `[keys.*]` tables, which
    /// the first start writes in full and would otherwise undo it. Returns `apply_table`'s warnings
    /// (none for a built-in profile; a unit test holds that).
    pub fn apply_profile(&mut self, profile: KeyProfile) -> Vec<String> {
        self.profile = Some(profile);
        let mut warnings = Vec::new();
        for mode in [
            Mode::Viewer,
            Mode::Grid,
            Mode::Compare,
            Mode::Video,
            Mode::Tiles,
        ] {
            let entries: Vec<(String, String)> = profile
                .entries()
                .iter()
                .filter(|(m, _, _)| *m == mode)
                .map(|(_, k, c)| (k.to_string(), c.to_string()))
                .collect();
            warnings.extend(
                self.apply_table(mode, &entries)
                    .into_iter()
                    .map(|w| format!("key profile {}: {w}", profile.name())),
            );
        }
        warnings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn angle_brackets_move_on_pictures_as_on_videos() {
        // D-185: holding > riffles a folder of pictures and videos alike
        let km = Keymap::defaults();
        for mode in [Mode::Viewer, Mode::Video] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('<'))),
                Some(Command::Prev),
                "{mode:?}"
            );
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('>'))),
                Some(Command::Next),
                "{mode:?}"
            );
        }
    }

    #[test]
    fn tiles_keep_only_focus_fill_and_close() {
        // D-226: Tab / shift+Tab, alt+arrows, alt+enter, q are blik's; the rest is the focused mpv's
        let km = Keymap::defaults();
        let look = |k: KeyChord| km.lookup(Mode::Tiles, &k);
        let p = KeyChord::plain;
        let shift = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        let alt = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    ..Mods::NONE
                },
            )
        };
        assert_eq!(look(p(Key::Tab)), Some(Command::TileNext));
        assert_eq!(look(shift(Key::Tab)), Some(Command::TilePrev));
        let ctrl = |shift: bool| {
            KeyChord::new(
                Key::Tab,
                Mods {
                    ctrl: true,
                    shift,
                    ..Mods::NONE
                },
            )
        };
        // D-277: Ctrl+Tab cycles too, in both key sets (the controller binds Tab on a tile)
        assert_eq!(look(ctrl(false)), Some(Command::TileNext));
        assert_eq!(look(ctrl(true)), Some(Command::TilePrev));
        let mut mpv = Keymap::defaults();
        assert_eq!(mpv.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(
            mpv.lookup(Mode::Tiles, &ctrl(false)),
            Some(Command::TileNext)
        );
        assert_eq!(
            mpv.lookup(Mode::Tiles, &ctrl(true)),
            Some(Command::TilePrev)
        );
        // D-278: i is blik's panel on a tile too, shift+i mpv's stats, in both key sets
        for k in [&km, &mpv] {
            assert_eq!(
                k.lookup(Mode::Tiles, &p(Key::Char('i'))),
                Some(Command::ToggleInfo)
            );
            assert_eq!(
                k.lookup(Mode::Tiles, &shift(Key::Char('i'))),
                Some(Command::VideoStats)
            );
        }
        assert_eq!(look(alt(Key::Left)), Some(Command::TileLeft));
        assert_eq!(look(alt(Key::Right)), Some(Command::TileRight));
        assert_eq!(look(alt(Key::Up)), Some(Command::TileUp));
        assert_eq!(look(alt(Key::Down)), Some(Command::TileDown));
        assert_eq!(look(alt(Key::Enter)), Some(Command::TileFill));
        assert_eq!(look(p(Key::Char('q'))), Some(Command::TileClose));
        assert_eq!(look(alt(Key::Char('l'))), Some(Command::TilesLayout));
        assert_eq!(look(shift(Key::Char('w'))), Some(Command::TilesToggle));
        // mpv's keys reach the tile: arrows, space, m, <, >, digits, Enter
        for k in [
            Key::Left,
            Key::Right,
            Key::Space,
            Key::Char('m'),
            Key::Char('<'),
            Key::Char('>'),
            Key::Char('1'),
            Key::Enter,
            Key::Char('w'),
        ] {
            assert_eq!(look(p(k)), None, "{k:?}");
        }
        // shift+w opens the tiles from the viewer and the grid
        for mode in [Mode::Viewer, Mode::Grid] {
            assert_eq!(
                km.lookup(mode, &shift(Key::Char('w'))),
                Some(Command::TilesToggle),
                "{mode:?}"
            );
        }
        for c in [
            Command::TilesToggle,
            Command::TileNext,
            Command::TilePrev,
            Command::TileLeft,
            Command::TileRight,
            Command::TileUp,
            Command::TileDown,
            Command::TileFill,
            Command::TileClose,
            Command::TilesLayout,
        ] {
            assert_eq!(c.name().parse::<Command>(), Ok(c), "{}", c.name());
            assert_eq!(c.group(), "tiles");
            assert!(!c.repeats(), "{}", c.name());
        }
    }

    #[test]
    fn a_video_keeps_only_blik_file_actions() {
        let km = Keymap::defaults();
        let look = |k: KeyChord| km.lookup(Mode::Video, &k);
        let p = KeyChord::plain;
        let ctrl = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    ctrl: true,
                    ..Mods::NONE
                },
            )
        };
        // mpv's: arrows, space, m, 0, f, s, comma / period, l - nothing of blik's; i is blik's info
        // and shift+i mpv's stats page through blik (D-274)
        for k in [
            Key::Right,
            Key::Left,
            Key::Up,
            Key::Down,
            Key::Space,
            Key::Char('m'),
            Key::Char('0'),
            Key::Char('f'),
            Key::Char('s'),
            Key::Char(','),
            Key::Char('.'),
            Key::Char('l'),
            Key::Char('p'),
        ] {
            assert_eq!(look(p(k)), None, "{k:?} is mpv's on a video");
        }
        assert_eq!(look(p(Key::Char('i'))), Some(Command::ToggleInfo));
        assert_eq!(
            look(KeyChord::new(
                Key::Char('i'),
                Mods {
                    shift: true,
                    ..Mods::NONE
                }
            )),
            Some(Command::VideoStats)
        );
        assert_eq!(look(p(Key::Char('>'))), Some(Command::Next));
        assert_eq!(look(p(Key::Char('<'))), Some(Command::Prev));
        assert_eq!(look(p(Key::Delete)), Some(Command::Trash));
        assert_eq!(look(ctrl(Key::Char('m'))), Some(Command::MarkToggle));
        assert_eq!(look(p(Key::Char('9'))), Some(Command::MoveToTarget(9)));
        assert_eq!(look(p(Key::Char('q'))), Some(Command::Quit));
        assert_eq!(look(p(Key::Enter)), Some(Command::ToggleGrid));
        // alt+x: the video tools (D-197), the picture's convert key; mpv binds no alt+x
        let alt_x = KeyChord::new(
            Key::Char('x'),
            Mods {
                alt: true,
                ..Mods::NONE
            },
        );
        assert_eq!(look(alt_x), Some(Command::VideoTools));
        assert_eq!(km.lookup(Mode::Viewer, &alt_x), Some(Command::Convert));
        // the viewer keeps m as the mark
        assert_eq!(
            km.lookup(Mode::Viewer, &p(Key::Char('m'))),
            Some(Command::MarkToggle)
        );
    }

    #[test]
    fn the_help_lists_the_mpv_keys_blik_does_not_take() {
        for (keys, _) in MPV_VIDEO_KEYS {
            for k in keys {
                assert!(k.parse::<KeyChord>().is_ok(), "{k}");
            }
        }
        let mut km = Keymap::defaults();
        let all: usize = MPV_VIDEO_KEYS.iter().map(|(k, _)| k.len()).sum();
        let count = |rows: &[(Vec<&str>, &str)]| rows.iter().map(|(k, _)| k.len()).sum::<usize>();
        // the defaults take none of mpv's keys; a cull target digit is blik's only while armed
        assert_eq!(count(&km.mpv_video_keys(false)), all);
        let armed = km.mpv_video_keys(true);
        let volume = armed.iter().find(|(_, w)| w.starts_with("volume"));
        assert_eq!(volume.map(|(k, _)| k.clone()), Some(vec!["0"]), "{armed:?}");
        assert!(km.video_takes(&KeyChord::plain(Key::Char('9')), true));
        assert!(!km.video_takes(&KeyChord::plain(Key::Char('9')), false));
        // a swapped m (D-180: config can swap it) drops the mute row; space alone leaves p in pause
        let w = km.apply_table(
            Mode::Video,
            &[
                ("m".into(), "mark_toggle".into()),
                ("space".into(), "next".into()),
            ],
        );
        assert!(w.is_empty(), "{w:?}");
        let rows = km.mpv_video_keys(false);
        assert!(!rows.iter().any(|(_, w)| *w == "mute"), "{rows:?}");
        let pause = rows.iter().find(|(_, w)| *w == "pause");
        assert_eq!(pause.map(|(k, _)| k.clone()), Some(vec!["p"]), "{rows:?}");
        assert_eq!(count(&rows), all - 2);
    }

    #[test]
    fn apply_table_warns_on_same_key_spellings_and_super() {
        let mut km = Keymap::defaults();
        let entries = vec![
            ("escape".to_string(), "next".to_string()),
            ("esc".to_string(), "none".to_string()),
            ("super+x".to_string(), "fit".to_string()),
            ("L".to_string(), "prev".to_string()),
            ("l".to_string(), "next".to_string()),
        ];
        let w = km.apply_table(Mode::Viewer, &entries);
        assert_eq!(w.len(), 3, "{w:?}");
        assert!(
            w[0].contains("'esc' is the same key as 'escape'"),
            "{}",
            w[0]
        );
        assert!(w[1].contains("super modifier"), "{}", w[1]);
        assert!(w[2].contains("'l' is the same key as 'L'"), "{}", w[2]);
        // Later line wins: esc = none unbound it; l = next won over L = prev.
        assert_eq!(km.lookup(Mode::Viewer, &KeyChord::plain(Key::Esc)), None);
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('l'))),
            Some(Command::Next)
        );
    }

    #[test]
    fn help_lists_the_live_keymap_grouped() {
        let mut km = Keymap::defaults();
        for mode in [Mode::Viewer, Mode::Grid, Mode::Tree] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('?'))),
                Some(Command::Help)
            );
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::F(1))),
                Some(Command::Help)
            );
            // every bound command sits in a known section, sections come in display order
            let rows = km.bindings(mode);
            let ranks: Vec<usize> = rows
                .iter()
                .map(|(_, c)| {
                    Command::GROUPS
                        .iter()
                        .position(|g| *g == c.group())
                        .unwrap()
                })
                .collect();
            assert!(
                ranks.windows(2).all(|w| w[0] <= w[1]),
                "{mode:?} ordered by section"
            );
        }
        let w = km.apply_table(
            Mode::Viewer,
            &[
                ("x".to_string(), "help".to_string()),
                ("q".to_string(), "none".to_string()),
            ],
        );
        assert!(w.is_empty(), "{w:?}");
        let rows = km.bindings(Mode::Viewer);
        assert!(
            rows.contains(&("x".to_string(), Command::Help)),
            "config binding listed"
        );
        assert!(!rows.iter().any(|(k, _)| k == "q"), "unbound key gone");
        let help: Vec<&str> = rows
            .iter()
            .filter(|(_, c)| *c == Command::Help)
            .map(|(k, _)| k.as_str())
            .collect();
        assert_eq!(help, ["?", "x", "f1", "shift+/"], "shortest chords first");
    }

    #[test]
    fn compare_keys_sit_over_the_viewer_keys() {
        let km = Keymap::defaults();
        let look = |m, c| km.lookup(m, &KeyChord::plain(Key::Char(c)));
        assert_eq!(look(Mode::Viewer, 'd'), Some(Command::CompareToggle));
        assert_eq!(look(Mode::Compare, 'x'), Some(Command::CompareSwap));
        assert_eq!(look(Mode::Viewer, 'x'), None);
        // the viewer's keys still work inside compare, Esc closes compare instead of quitting
        assert_eq!(look(Mode::Compare, 'l'), Some(Command::Next));
        assert_eq!(
            km.lookup(Mode::Compare, &KeyChord::plain(Key::Esc)),
            Some(Command::CompareToggle)
        );
        let rows = km.bindings(Mode::Compare);
        assert!(rows.contains(&("esc".to_string(), Command::CompareToggle)));
        assert!(!rows
            .iter()
            .any(|r| r == &("esc".to_string(), Command::Quit)));
    }

    #[test]
    fn collage_keys_sit_over_the_viewer_keys() {
        let km = Keymap::defaults();
        let look = |m, k| km.lookup(m, &KeyChord::plain(k));
        assert_eq!(
            look(Mode::Viewer, Key::Char('w')),
            Some(Command::CollageToggle)
        );
        assert_eq!(
            look(Mode::Viewer, Key::Char('[')),
            Some(Command::SlideshowSlower)
        );
        assert_eq!(
            look(Mode::Viewer, Key::Char(']')),
            Some(Command::SlideshowFaster)
        );
        assert_eq!(
            look(Mode::Collage, Key::Char('l')),
            Some(Command::CollageRight)
        );
        assert_eq!(
            look(Mode::Collage, Key::Char('j')),
            Some(Command::CollageDown)
        );
        assert_eq!(
            look(Mode::Collage, Key::Space),
            Some(Command::CollagePageNext)
        );
        assert_eq!(look(Mode::Collage, Key::Plus), Some(Command::CollageMore));
        assert_eq!(look(Mode::Collage, Key::Enter), Some(Command::CollageOpen));
        assert_eq!(look(Mode::Collage, Key::Esc), Some(Command::CollageToggle));
        // the viewer's keys still work inside the collage
        assert_eq!(
            look(Mode::Collage, Key::Char('s')),
            Some(Command::ToggleSlideshow)
        );
        assert_eq!(look(Mode::Collage, Key::Char('q')), Some(Command::Quit));
        let rows = km.bindings(Mode::Collage);
        assert!(rows.contains(&("esc".to_string(), Command::CollageToggle)));
        assert!(!rows.iter().any(|r| r == &("l".to_string(), Command::Next)));
        assert!(Command::CollageRight.repeats() && !Command::CollageToggle.repeats());
    }

    #[test]
    fn a_full_size_collage_video_keeps_the_collage_way_back_and_out_only() {
        let km = Keymap::defaults();
        let take = |k| km.collage_video_takes(&KeyChord::plain(k));
        // over [keys.video]'s Enter (the grid) and Esc (quit)
        assert_eq!(take(Key::Enter), Some(Command::CollageOpen));
        assert_eq!(take(Key::Esc), Some(Command::CollageToggle));
        assert_eq!(take(Key::Char('w')), Some(Command::CollageToggle));
        // the collage's other keys are the video's (Right seeks, space pauses, v cycles subtitles)
        assert_eq!(take(Key::Right), None);
        assert_eq!(take(Key::Space), None);
        assert_eq!(take(Key::Char('v')), None);
        assert_eq!(take(Key::Char('q')), None);
    }

    #[test]
    fn w_on_a_video_is_the_collage_and_never_mpv_s() {
        // D-264: the owner gave up mpv's w (panscan -0.1) for it; W stays mpv's
        let km = Keymap::defaults();
        let w = KeyChord::plain(Key::Char('w'));
        assert_eq!(km.lookup(Mode::Video, &w), Some(Command::CollageToggle));
        assert!(km.video_takes(&w, false));
        // the `?` help: among blik's video keys, never among mpv's
        assert!(km
            .bindings(Mode::Video)
            .contains(&("w".to_string(), Command::CollageToggle)));
        assert!(!km
            .mpv_video_keys(false)
            .iter()
            .any(|(keys, _)| keys.contains(&"w")));
        let mut mpv = Keymap::defaults();
        assert_eq!(mpv.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(mpv.lookup(Mode::Video, &w), Some(Command::CollageToggle));
    }

    #[test]
    fn the_palette_opens_on_colon_everywhere_and_ctrl_p_but_on_a_video_and_the_tiles() {
        let km = Keymap::defaults();
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        for mode in [
            Mode::Viewer,
            Mode::Grid,
            Mode::Tree,
            Mode::Compare,
            Mode::Collage,
            Mode::Video,
            Mode::Tiles,
        ] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char(':'))),
                Some(Command::Palette),
                "{mode:?}"
            );
        }
        for mode in [
            Mode::Viewer,
            Mode::Grid,
            Mode::Tree,
            Mode::Compare,
            Mode::Collage,
        ] {
            assert_eq!(
                km.lookup(mode, &ch("ctrl+p")),
                Some(Command::Palette),
                "{mode:?}"
            );
        }
        // D-330: mpv's menu (ctrl+p) on a video and on a tile
        assert_eq!(km.lookup(Mode::Video, &ch("ctrl+p")), None);
        assert_eq!(km.lookup(Mode::Tiles, &ch("ctrl+p")), None);
        let mut mpv = Keymap::defaults();
        assert_eq!(mpv.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(
            mpv.lookup(Mode::Viewer, &KeyChord::plain(Key::Char(':'))),
            Some(Command::Palette)
        );
    }

    #[test]
    fn write_back_default_binds_in_viewer_and_grid() {
        let km = Keymap::defaults();
        let alt = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    ..Mods::NONE
                },
            )
        };
        let alt_shift = |k: Key| {
            KeyChord::new(
                k,
                Mods {
                    alt: true,
                    shift: true,
                    ..Mods::NONE
                },
            )
        };
        for mode in [Mode::Viewer, Mode::Grid] {
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('r'))),
                Some(Command::WriteRotateCW)
            );
            assert_eq!(
                km.lookup(mode, &alt_shift(Key::Char('r'))),
                Some(Command::WriteRotateCCW)
            );
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('h'))),
                Some(Command::WriteFlipHorizontal)
            );
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('v'))),
                Some(Command::WriteFlipVertical)
            );
        }
        // Exports work from both views (the marked-or-current set).
        for mode in [Mode::Viewer, Mode::Grid] {
            assert_eq!(km.lookup(mode, &alt(Key::Char('s'))), Some(Command::Shrink));
            assert_eq!(
                km.lookup(mode, &alt_shift(Key::Char('s'))),
                Some(Command::ShrinkPrompt)
            );
            assert_eq!(
                km.lookup(mode, &alt(Key::Char('x'))),
                Some(Command::Convert)
            );
        }
        // Crop is viewer-only (the grid has no full-size view to frame on).
        assert_eq!(
            km.lookup(Mode::Viewer, &alt(Key::Char('c'))),
            Some(Command::Crop)
        );
        assert_eq!(km.lookup(Mode::Grid, &alt(Key::Char('c'))), None);
        // The unmodified letters keep their navigation/view meanings.
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('h'))),
            Some(Command::Prev)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('r'))),
            Some(Command::RotateCW)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('c'))),
            Some(Command::ToggleCullArm)
        );
    }

    #[test]
    fn tree_table_digits_set_targets_and_never_cull() {
        let km = Keymap::defaults();
        for n in 1..=9u8 {
            let chord = KeyChord::plain(Key::Char(char::from_digit(n as u32, 10).unwrap()));
            assert_eq!(km.lookup(Mode::Tree, &chord), Some(Command::SetTarget(n)));
            assert_eq!(
                km.lookup(Mode::Viewer, &chord),
                Some(Command::MoveToTarget(n))
            );
        }
        for mode in [Mode::Viewer, Mode::Grid, Mode::Tree] {
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Char('t'))),
                Some(Command::ToggleTree),
                "{} table toggles the panel",
                mode.name()
            );
            assert_eq!(
                km.lookup(mode, &KeyChord::plain(Key::Tab)),
                Some(Command::TreeHop)
            );
        }
        assert_eq!(
            km.lookup(Mode::Tree, &KeyChord::plain(Key::Enter)),
            Some(Command::TreeOpen)
        );
        assert_eq!(
            km.lookup(Mode::Tree, &KeyChord::plain(Key::Delete)),
            None,
            "no cull keys in the tree table"
        );
        assert!(Command::TreeDown.repeats() && !Command::SetTarget(1).repeats());
    }

    #[test]
    fn a_plus_typed_with_shift_is_plus_until_it_has_a_binding_of_its_own() {
        // a US keyboard types + as shift and =; the keypad and other layouts send it alone
        let chord = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        for (mode, does) in [
            (Mode::Viewer, Command::ZoomIn),
            (Mode::Compare, Command::ZoomIn),
            (Mode::Grid, Command::GridLarger),
            (Mode::Collage, Command::CollageMore),
        ] {
            assert_eq!(km.lookup(mode, &chord("plus")), Some(does), "{mode:?}");
            assert_eq!(
                km.lookup(mode, &chord("shift+plus")),
                Some(does),
                "{mode:?}"
            );
        }
        assert_eq!(km.lookup(Mode::Viewer, &chord("ctrl+shift+plus")), None);
        // a shifted key that is no typed + keeps its own meaning
        assert_eq!(km.lookup(Mode::Viewer, &chord("shift+minus")), None);
        km.table_mut(Mode::Viewer)
            .insert(chord("shift+plus"), Command::Fit);
        assert_eq!(
            km.lookup(Mode::Viewer, &chord("shift+plus")),
            Some(Command::Fit)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &chord("plus")),
            Some(Command::ZoomIn)
        );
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
        // digit row is now cull target slots (bare = move, shift = copy); 0 cycles scale mode.
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('2'))),
            Some(Command::MoveToTarget(2))
        );
        assert_eq!(
            km.lookup(
                Mode::Viewer,
                &KeyChord::new(
                    Key::Char('3'),
                    Mods {
                        shift: true,
                        ..Mods::NONE
                    }
                )
            ),
            Some(Command::CopyToTarget(3))
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Char('0'))),
            Some(Command::ScaleCycleNext)
        );
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Delete)),
            Some(Command::Trash)
        );
    }

    #[test]
    fn grid_mode_and_enter_toggle() {
        let km = Keymap::defaults();
        // Enter toggles the grid from either mode.
        assert_eq!(
            km.lookup(Mode::Viewer, &KeyChord::plain(Key::Enter)),
            Some(Command::ToggleGrid)
        );
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Enter)),
            Some(Command::ToggleGrid)
        );
        // grid cell nav reuses next/prev.
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Right)),
            Some(Command::Next)
        );
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Char('h'))),
            Some(Command::Prev)
        );
        // grid has no viewer-only binds (e.g. fit).
        assert_eq!(
            km.lookup(Mode::Grid, &KeyChord::plain(Key::Char('f'))),
            None
        );
    }

    #[test]
    fn grid_nav_and_cull_binds() {
        let km = Keymap::defaults();
        let g = |chord: KeyChord| km.lookup(Mode::Grid, &chord);
        // row + page nav (grid-specific; the viewer binds j/k to next/prev instead)
        assert_eq!(g(KeyChord::plain(Key::Down)), Some(Command::GridDown));
        assert_eq!(g(KeyChord::plain(Key::Char('j'))), Some(Command::GridDown));
        assert_eq!(g(KeyChord::plain(Key::Up)), Some(Command::GridUp));
        assert_eq!(g(KeyChord::plain(Key::Char('k'))), Some(Command::GridUp));
        assert_eq!(
            g(KeyChord::plain(Key::PageDown)),
            Some(Command::GridPageDown)
        );
        assert_eq!(g(KeyChord::plain(Key::PageUp)), Some(Command::GridPageUp));
        // the cells' size (T-307): the viewer's zoom keys
        for (k, c) in [
            (Key::Plus, Command::GridLarger),
            (Key::Equals, Command::GridLarger),
            (Key::Minus, Command::GridSmaller),
        ] {
            assert_eq!(g(KeyChord::plain(k)), Some(c));
        }
        // cull from the grid: same commands as the viewer
        assert_eq!(g(KeyChord::plain(Key::Delete)), Some(Command::Trash));
        assert_eq!(g(KeyChord::plain(Key::Char('u'))), Some(Command::Undo));
        assert_eq!(
            g(KeyChord::plain(Key::Char('m'))),
            Some(Command::MarkToggle)
        );
        assert_eq!(
            g(KeyChord::plain(Key::Char('1'))),
            Some(Command::MoveToTarget(1))
        );
        assert_eq!(
            g(KeyChord::new(
                Key::Char('2'),
                Mods {
                    shift: true,
                    ..Mods::NONE
                }
            )),
            Some(Command::CopyToTarget(2))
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

    /// The `mpv` profile (T-080, D-154): mpv's keys where their action shows on a picture, blik's
    /// own everywhere else, laid over a keymap that already holds the config's full tables.
    #[test]
    fn the_range_and_invert_marks_in_both_modes_and_both_key_sets() {
        // T-329 (D-341 R1): alt+shift+m and ctrl+shift+m in the viewer and the grid, kept by mpv's
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        for round in 0..2 {
            for mode in [Mode::Viewer, Mode::Grid] {
                assert_eq!(
                    km.lookup(mode, &ch("alt+shift+m")),
                    Some(Command::MarkRange),
                    "{mode:?} round {round}"
                );
                assert_eq!(
                    km.lookup(mode, &ch("ctrl+shift+m")),
                    Some(Command::MarkInvert),
                    "{mode:?} round {round}"
                );
            }
            assert_eq!(km.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        }
        assert_eq!("mark_range".parse::<Command>(), Ok(Command::MarkRange));
        assert_eq!(Command::MarkInvert.name(), "mark_invert");
    }

    #[test]
    fn group_keys_on_pictures_and_in_the_grid_never_on_a_video() {
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        for profile in [None, Some(KeyProfile::Mpv)] {
            let mut km = Keymap::defaults();
            if let Some(p) = profile {
                assert_eq!(km.apply_profile(p), Vec::<String>::new());
            }
            for mode in [Mode::Viewer, Mode::Grid] {
                assert_eq!(km.lookup(mode, &ch("ctrl+right")), Some(Command::GroupNext));
                assert_eq!(km.lookup(mode, &ch("ctrl+left")), Some(Command::GroupPrev));
            }
            // on a video they stay mpv's subtitle seek (D-341 R5)
            assert!(!km.video_takes(&ch("ctrl+right"), false));
            assert!(!km.video_takes(&ch("ctrl+left"), false));
        }
    }

    #[test]
    fn mpv_profile_binds_mpv_keys_and_keeps_the_rest() {
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        assert_eq!(km.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        let v = |s: &str| km.lookup(Mode::Viewer, &ch(s));
        assert_eq!(v(">"), Some(Command::Next));
        assert_eq!(v("enter"), Some(Command::Next));
        assert_eq!(v("<"), Some(Command::Prev));
        assert_eq!(v("shift+home"), Some(Command::First));
        assert_eq!(v("shift+end"), Some(Command::Last));
        assert_eq!(v("f"), Some(Command::ToggleFullscreen));
        assert_eq!(v("esc"), Some(Command::FullscreenOff));
        assert_eq!(v("space"), Some(Command::TogglePlay));
        assert_eq!(v("p"), Some(Command::TogglePlay));
        assert_eq!(v("q"), Some(Command::Quit));
        assert_eq!(v("shift+q"), Some(Command::Quit));
        assert_eq!(v("ctrl+w"), Some(Command::Quit));
        // D-274: i is blik's info in both key sets; shift+i is mpv's stats page, on a video only
        assert_eq!(v("i"), Some(Command::ToggleInfo));
        assert_eq!(v("shift+i"), None);
        assert_eq!(v("alt+left"), Some(Command::PanRight));
        assert_eq!(v("alt+right"), Some(Command::PanLeft));
        assert_eq!(v("alt+up"), Some(Command::PanDown));
        assert_eq!(v("alt+down"), Some(Command::PanUp));
        assert_eq!(v("alt+shift+plus"), Some(Command::ZoomIn));
        assert_eq!(v("alt+minus"), Some(Command::ZoomOut));
        assert_eq!(v("alt+backspace"), Some(Command::Fit));
        assert_eq!(v("f8"), Some(Command::ToggleGrid));
        assert_eq!(v("shift+enter"), Some(Command::ToggleGrid));
        assert_eq!(v("delete"), None);
        // Keys mpv spends on video, audio or subtitles keep blik's action ("where it shows", H-67).
        assert_eq!(v("right"), Some(Command::Next));
        assert_eq!(v("left"), Some(Command::Prev));
        assert_eq!(v("backspace"), Some(Command::Prev));
        assert_eq!(v("home"), Some(Command::ScrollTop));
        assert_eq!(v("r"), Some(Command::RotateCW));
        assert_eq!(v("d"), Some(Command::CompareToggle));
        assert_eq!(v("w"), Some(Command::CollageToggle));
        assert_eq!(v("s"), Some(Command::ToggleSlideshow));
        assert_eq!(v("0"), Some(Command::ScaleCycleNext));
        assert_eq!(v("m"), Some(Command::MarkToggle));
        assert_eq!(v("o"), Some(Command::OpenWithMenu));
        // T-164 (D-253): untouched by the mpv profile
        assert_eq!(v("shift+o"), Some(Command::SortNext));
        // T-328 (D-341 R5): free on pictures in both key sets
        assert_eq!(v("ctrl+right"), Some(Command::GroupNext));
        assert_eq!(v("ctrl+left"), Some(Command::GroupPrev));
        assert_eq!(v("alt+m"), Some(Command::MarkBelow));
        assert_eq!(v("alt+d"), Some(Command::MarkDupesKeepSharpest));
        assert_eq!(v("u"), Some(Command::Undo));
        assert_eq!(v("ctrl+c"), Some(Command::CopyImage));
        let g = |s: &str| km.lookup(Mode::Grid, &ch(s));
        assert_eq!(g("esc"), Some(Command::FullscreenOff));
        assert_eq!(g("f8"), Some(Command::ToggleGrid));
        assert_eq!(g("shift+enter"), Some(Command::ToggleGrid));
        assert_eq!(g("enter"), Some(Command::ToggleGrid));
        assert_eq!(g("delete"), None);
        let c = |s: &str| km.lookup(Mode::Compare, &ch(s));
        assert_eq!(c("ctrl+d"), Some(Command::CompareLink));
        assert_eq!(c("esc"), Some(Command::CompareToggle));
        assert_eq!(c("delete"), None);
        // On a video (T-195, D-247): Esc leaves fullscreen, Enter the next file, Delete goes to mpv.
        let vid = |s: &str| km.lookup(Mode::Video, &ch(s));
        assert_eq!(vid("esc"), Some(Command::FullscreenOff));
        assert_eq!(vid("enter"), Some(Command::Next));
        assert_eq!(vid("delete"), None);
        assert!(!km.video_takes(&ch("delete"), false));
        assert_eq!(vid("q"), Some(Command::Quit));
        assert_eq!(vid("ctrl+m"), Some(Command::MarkToggle));
        // T-207 (D-259): the grid on a video too, and blik keeps both keys from mpv
        assert_eq!(vid("f8"), Some(Command::ToggleGrid));
        assert_eq!(vid("shift+enter"), Some(Command::ToggleGrid));
        assert!(km.video_takes(&ch("f8"), false));
        let t = |s: &str| km.lookup(Mode::Tiles, &ch(s));
        assert_eq!(t("esc"), Some(Command::FullscreenOff));
        assert_eq!(t("q"), Some(Command::TileClose));
        // Without the profile, the defaults are untouched.
        let d = Keymap::defaults();
        assert_eq!(
            d.lookup(Mode::Viewer, &ch("enter")),
            Some(Command::ToggleGrid)
        );
        assert_eq!(d.lookup(Mode::Viewer, &ch("esc")), Some(Command::Quit));
        assert_eq!(d.lookup(Mode::Viewer, &ch("delete")), Some(Command::Trash));
        assert_eq!(d.lookup(Mode::Video, &ch("esc")), Some(Command::Quit));
        assert_eq!(
            d.lookup(Mode::Video, &ch("enter")),
            Some(Command::ToggleGrid)
        );
        assert_eq!(d.lookup(Mode::Video, &ch("delete")), Some(Command::Trash));
        // T-207 (D-259): Esc never quits the tiles window, Shift+Enter is the grid with blik's keys too
        assert_eq!(
            d.lookup(Mode::Tiles, &ch("esc")),
            Some(Command::FullscreenOff)
        );
        for mode in [Mode::Viewer, Mode::Grid, Mode::Video] {
            assert_eq!(
                d.lookup(mode, &ch("shift+enter")),
                Some(Command::ToggleGrid),
                "{mode:?}"
            );
        }
    }

    /// A config written before 0.6.74 says `escape = "quit"` in `[keys.tiles]`; the mpv profile, laid
    /// over it, still keeps Esc off quit (T-207, D-259: the controller's helpers read the owner's
    /// config).
    #[test]
    fn the_mpv_profile_keeps_esc_off_quit_over_an_old_tiles_table() {
        let ch = |s: &str| s.parse::<KeyChord>().unwrap();
        let mut km = Keymap::defaults();
        let old = vec![("escape".to_string(), "quit".to_string())];
        assert_eq!(km.apply_table(Mode::Tiles, &old), Vec::<String>::new());
        assert_eq!(km.lookup(Mode::Tiles, &ch("esc")), Some(Command::Quit));
        assert_eq!(km.apply_profile(KeyProfile::Mpv), Vec::<String>::new());
        assert_eq!(
            km.lookup(Mode::Tiles, &ch("esc")),
            Some(Command::FullscreenOff)
        );
    }

    #[test]
    fn mouse_clicks_by_key_profile() {
        use MouseButton::*;
        let mpv = Some(KeyProfile::Mpv);
        // normal mode: left next, right prev (click_navigates), middle fit; mpv's own on a video
        assert_eq!(picture_click(None, true, Left), Some(Command::Next));
        assert_eq!(picture_click(None, true, Right), Some(Command::Prev));
        assert_eq!(picture_click(None, true, Middle), Some(Command::Fit));
        assert_eq!(picture_click(None, false, Left), None);
        assert_eq!(picture_click(None, false, Right), None);
        assert_eq!(picture_click(None, false, Middle), Some(Command::Fit));
        assert_eq!(picture_click(None, true, Back), None);
        assert!(!video_click_pauses(None, Right));
        // The controller's mode (D-337): right always pauses, middle is the previous picture
        assert_eq!(picture_click(mpv, true, Left), Some(Command::Next));
        assert_eq!(picture_click(mpv, true, Right), Some(Command::TogglePlay));
        assert_eq!(picture_click(mpv, false, Right), Some(Command::TogglePlay));
        assert_eq!(picture_click(mpv, true, Middle), Some(Command::Prev));
        assert_eq!(picture_click(mpv, false, Middle), Some(Command::Fit));
        assert!(video_click_pauses(mpv, Right));
        for b in [Left, Middle, Back, Forward] {
            assert!(!video_click_pauses(mpv, b), "{b:?}");
        }
        // the profile is remembered by the keymap that carries it
        let mut km = Keymap::defaults();
        assert_eq!(km.profile(), None);
        assert!(km.apply_profile(KeyProfile::Mpv).is_empty());
        assert_eq!(km.profile(), mpv);
    }

    #[test]
    fn key_profile_names() {
        assert_eq!("mpv".parse::<KeyProfile>(), Ok(KeyProfile::Mpv));
        assert_eq!(KeyProfile::Mpv.name(), "mpv");
        let e = "vim".parse::<KeyProfile>().unwrap_err();
        assert!(
            e.contains("unknown key profile 'vim'") && e.contains("mpv"),
            "{e}"
        );
        assert_eq!(
            "fullscreen_off".parse::<Command>(),
            Ok(Command::FullscreenOff)
        );
    }
}
