//! Config loading + XDG path resolution, `init`, and the pacnew-style upgrade notice.
//! Follows the packaging standard's xdg-config-defaults.md:
//! - three-layer resolution: `BLIK_CONFIG_HOME` (names the dir) > `XDG_CONFIG_HOME`/blik > `~/.config/blik`;
//! - the tool runs fully with NO config file (built-in defaults apply in-process);
//! - a user config is created by an explicit `init`, or once by the GUI's first-run question (D-126,
//!   ds's way, superseding the standard's init-only rule here): the full template with `[ui] chrome`
//!   set to the answer, written only when no config exists - never by a package, a CLI subcommand, a
//!   selftest, a controller-driven (`--input-ipc-server`) start or the bench;
//! - on an upgrade that changed the shipped defaults, write `config.toml.new` beside the user's file
//!   (marker advances before the write; a failure is printed, never fatal; the user's file is never
//!   touched).
//!
//! Divergence from the standard, on purpose: blik OVERLAYS the user's config on the built-in defaults (so a
//! partial config tweaks one key rather than disabling every unlisted key - the right model for a keymap).
//! The defaults live in the shipped `DEFAULT_CONFIG` template that `init` writes complete, so there is no
//! hidden overriding layer. The upgrade hash uses FNV-1a (change-detection), not filtrum's sha256.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::input::{Keymap, Mode};
use crate::scan::SortKey;
use crate::DEFAULT_CONFIG;

/// A line the `i` info overlay can show, selected + ordered by `[info] fields`. A field with nothing to show
/// (e.g. Rotation at 0, Frame on a still) renders nothing. The front-end maps each to its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoField {
    Name,
    Index,
    Path,
    Dims,
    Format,
    Size,
    MTime,
    Zoom,
    Rotation,
    Frame,
    /// T-106 (D-282): the EXIF camera (Make + Model), lens, exposure time, f-number, ISO, focal
    /// length and capture date; the XMP sidecar's rating and label; the plugins' lines, the histogram
    /// and the swatches, at this place.
    Camera,
    Lens,
    Exposure,
    Aperture,
    Iso,
    Focal,
    Taken,
    Rating,
    Label,
    Plugins,
    /// T-052 (D-285): what colour management did, `colour: Display P3 -> sRGB` (viewer only).
    Colour,
}

impl InfoField {
    /// A field read from the file's EXIF (once per picture, off the window thread).
    pub fn reads_exif(self) -> bool {
        use InfoField::*;
        matches!(
            self,
            Camera | Lens | Exposure | Aperture | Iso | Focal | Taken
        )
    }
}

impl FromStr for InfoField {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "name" => Ok(InfoField::Name),
            "index" => Ok(InfoField::Index),
            "path" => Ok(InfoField::Path),
            "dims" | "size_px" | "dimensions" => Ok(InfoField::Dims),
            "format" | "fmt" => Ok(InfoField::Format),
            "size" | "bytes" => Ok(InfoField::Size),
            "mtime" | "modified" => Ok(InfoField::MTime),
            "zoom" | "scale" => Ok(InfoField::Zoom),
            "rotation" | "rotate" => Ok(InfoField::Rotation),
            "frame" | "frames" => Ok(InfoField::Frame),
            "camera" => Ok(InfoField::Camera),
            "lens" => Ok(InfoField::Lens),
            "exposure" | "shutter" => Ok(InfoField::Exposure),
            "aperture" | "fnumber" => Ok(InfoField::Aperture),
            "iso" => Ok(InfoField::Iso),
            "focal" => Ok(InfoField::Focal),
            "taken" => Ok(InfoField::Taken),
            "rating" => Ok(InfoField::Rating),
            "label" => Ok(InfoField::Label),
            "plugins" => Ok(InfoField::Plugins),
            "colour" | "color" => Ok(InfoField::Colour),
            other => Err(format!("unknown info field '{other}'")),
        }
    }
}

/// The default `i` overlay fields (a superset of the pre-v0.4 overlay, adding file size): the short
/// view (T-106).
pub fn default_info_fields() -> Vec<InfoField> {
    use InfoField::*;
    vec![Name, Index, Dims, Format, Size, Zoom, Rotation, Frame]
}

/// The full view's default (`[info] full_fields`, T-106, D-282): every short field, the path, the
/// colour profile (T-052) and mtime, the EXIF and XMP fields, then the plugins.
pub fn default_full_info_fields() -> Vec<InfoField> {
    use InfoField::*;
    vec![
        Name, Index, Path, Dims, Format, Colour, Size, MTime, Zoom, Rotation, Frame, Camera, Lens,
        Exposure, Aperture, Iso, Focal, Taken, Rating, Label, Plugins,
    ]
}

/// A line of a video's `i` overlay (T-211, D-274), `[info] video_fields`; the values come from
/// libmpv's own properties, as mpv's stats page reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoInfoField {
    Name,
    Index,
    Dims,
    /// The container and the video codec (`file-format`, `video-format`).
    Format,
    Size,
    MTime,
    /// `time-pos` / `duration`.
    Time,
    /// `container-fps`.
    Fps,
    /// `video-bitrate`.
    Bitrate,
    /// `audio-codec-name` and `audio-params/hr-channels`.
    Audio,
    /// `hwdec-current`.
    Hwdec,
    /// SDR / HDR from `video-params/gamma`, with `video-params/primaries`.
    Colour,
}

impl FromStr for VideoInfoField {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        use VideoInfoField::*;
        match s.trim().to_ascii_lowercase().as_str() {
            "name" => Ok(Name),
            "index" => Ok(Index),
            "dims" | "dimensions" => Ok(Dims),
            "format" => Ok(Format),
            "size" => Ok(Size),
            "mtime" => Ok(MTime),
            "time" => Ok(Time),
            "fps" => Ok(Fps),
            "bitrate" => Ok(Bitrate),
            "audio" => Ok(Audio),
            "hwdec" => Ok(Hwdec),
            "colour" | "color" => Ok(Colour),
            other => Err(format!("unknown video info field '{other}'")),
        }
    }
}

/// The default video overlay: all twelve lines, in D-274's order.
pub fn default_video_info_fields() -> Vec<VideoInfoField> {
    use VideoInfoField::*;
    vec![
        Name, Index, Dims, Format, Size, MTime, Time, Fps, Bitrate, Audio, Hwdec, Colour,
    ]
}

// --- path resolution ---------------------------------------------------------------------------------

/// Pure core of [`resolve`]: own override (names the dir directly) > XDG var (names the parent, +/blik) >
/// HOME + tail. An empty value counts as unset.
fn resolve_from(
    own: Option<&OsStr>,
    xdg: Option<&OsStr>,
    home: Option<&OsStr>,
    home_tail: &str,
) -> Option<PathBuf> {
    if let Some(v) = own.filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(v));
    }
    if let Some(v) = xdg.filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(v).join("blik"));
    }
    home.filter(|v| !v.is_empty())
        .map(|h| PathBuf::from(h).join(home_tail))
}

fn resolve(own_var: &str, xdg_var: &str, home_tail: &str) -> Option<PathBuf> {
    resolve_from(
        std::env::var_os(own_var).as_deref(),
        std::env::var_os(xdg_var).as_deref(),
        std::env::var_os("HOME").as_deref(),
        home_tail,
    )
}

/// Config dir: `BLIK_CONFIG_HOME` > `XDG_CONFIG_HOME`/blik > `~/.config/blik`.
pub fn config_dir() -> Option<PathBuf> {
    resolve("BLIK_CONFIG_HOME", "XDG_CONFIG_HOME", ".config/blik")
}

/// State dir (the upgrade marker lives here - state, not config/data): `BLIK_STATE_HOME` >
/// `XDG_STATE_HOME`/blik > `~/.local/state/blik`.
pub fn state_dir() -> Option<PathBuf> {
    resolve("BLIK_STATE_HOME", "XDG_STATE_HOME", ".local/state/blik")
}

/// The user config file: `<config_dir>/config.toml`.
pub fn config_file() -> Option<PathBuf> {
    Some(config_dir()?.join("config.toml"))
}

// --- loading -----------------------------------------------------------------------------------------

/// Default thumbnail-decode pool width. Bounds peak RSS: the pool decodes this many full-size images to RGBA
/// at once, and a huge source image is tens of MB decoded, so a wide pool on a folder of 4K images can hold
/// gigabytes of transient decode buffers. 6 keeps peak RSS modest while filling the grid fast; tune it with
/// `[perf] thumb_workers` (raise it on a big-RAM machine, lower it on a small one).
pub const DEFAULT_THUMB_WORKERS: usize = 6;
/// Accepted range for `[perf] thumb_workers` (a sanity bound, not a hardware limit).
const THUMB_WORKERS_RANGE: std::ops::RangeInclusive<i64> = 1..=64;
/// Default viewer decoded-pixel budget in MiB (`[perf] cache_mb`): what the prefetch cache may hold, and
/// what the prefetch radius is derived from (DESIGN O-14). 256 MiB = 4 full 16 MP frames, or a dozen
/// fit-size ones on a 3440x1440 output once neighbours are cached at fit size (O-8).
pub const DEFAULT_CACHE_MB: usize = 256;
/// Accepted range for `[perf] cache_mb`: below 32 MiB one 4K frame no longer fits; 4096 is a sanity cap.
const CACHE_MB_RANGE: std::ops::RangeInclusive<i64> = 32..=4096;
/// Default ceiling on one picture's decoded pixels in MiB (`[perf] decode_max_mb`, D-202): 2048 = a
/// 536 MP picture as RGBA. blik's own, in place of the image crate's 512 MiB, which refused a 216 MP PNG.
pub const DEFAULT_DECODE_MAX_MB: usize = 2048;
/// `[video] clip_back_frames_mib`'s default (D-308): 16 frames at a 4K window, 64 at 1080p.
pub const DEFAULT_CLIP_BACK_FRAMES_MIB: usize = 512;
/// Accepted range for `[video] clip_back_frames_mib`: 0 keeps none; 1 TiB is a sanity cap.
const CLIP_BACK_FRAMES_MIB_RANGE: std::ops::RangeInclusive<i64> = 0..=1_048_576;

/// Accepted range for `[perf] decode_max_mb`: 256 MiB holds a 67 MP picture; 65536 is a sanity cap.
const DECODE_MAX_MB_RANGE: std::ops::RangeInclusive<i64> = 256..=65536;
/// Default slideshow auto-advance interval, seconds (`[view] slideshow_secs`).
const DEFAULT_SLIDESHOW_SECS: f32 = 4.0;
/// The grid's starting cell side in points (`[grid] cell`, T-307, D-324) and its accepted range; the
/// grid's keys and ctrl+wheel move it inside the same range for the session.
pub const DEFAULT_GRID_CELL: usize = 160;
pub const GRID_CELL_RANGE: std::ops::RangeInclusive<i64> = 96..=512;
/// Default tree panel width in points (`[tree] width`) and its accepted range.
pub const DEFAULT_TREE_WIDTH: usize = 300;
const TREE_WIDTH_RANGE: std::ops::RangeInclusive<i64> = 160..=2000;
/// `[view] strip_height`'s default (T-505).
const DEFAULT_STRIP_HEIGHT: usize = 32;
/// Default number of remembered recent folders (`[tree] recent`; 0 = off) and its accepted range.
pub const DEFAULT_TREE_RECENT: usize = 20;
/// `[advanced] open_folder_limit` default (H-63, D-148): more pictures than this and File > Open folder...
/// refuses; 0 = no limit. The owner's home held about 95,700 (2026-10-12).
pub const DEFAULT_OPEN_FOLDER_LIMIT: usize = 20_000;
/// `[session] remember` default (T-012, D-088): folders whose last file is kept.
pub const DEFAULT_SESSION_REMEMBER: usize = 50;
/// `[cull] group_gap_s` default (T-328, D-341 R5): 3 s; a slow burst at one frame in 3 s stays one group.
pub const DEFAULT_GROUP_GAP_S: u32 = 3;
const SESSION_REMEMBER_RANGE: std::ops::RangeInclusive<i64> = 1..=1000;
const TREE_RECENT_RANGE: std::ops::RangeInclusive<i64> = 0..=100;
/// Accepted `slideshow_secs` (0.1s .. one day). Anything else - including the `inf` an absurd literal like
/// `1e300` becomes as f32 - would panic `Duration::from_secs_f32` in the front-end.
const SLIDESHOW_SECS_RANGE: std::ops::RangeInclusive<f64> = 0.1..=86_400.0;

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
    /// The CULL ARMED badge: the 1-9 keys move files (T-309).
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
    ("dark", include_str!("../themes/dark.toml")),
    ("black", include_str!("../themes/black.toml")),
    ("grey", include_str!("../themes/grey.toml")),
    (
        "high-contrast",
        include_str!("../themes/high-contrast.toml"),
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
fn theme_from_toml(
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
fn colors_from_toml(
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

/// `[log] events`' default (D-380): on while blik's version major is 0 (a development version, every
/// build before the public release), off from 1.0, where only an explicit `events = true` turns it on.
/// default-config.toml's commented line says the same; `template_reproduces_defaults` fails at 1.0
/// until the template's `# events = true` becomes `# events = false`.
pub const LOG_EVENTS_DEFAULT: bool = matches!(env!("CARGO_PKG_VERSION_MAJOR").as_bytes(), [b'0']);

/// The outcome of loading config: the (overlaid) keymap, cull target folders (slots 1..=9, index 0 -> slot
/// 1), performance tunables, non-fatal warnings, and the file actually read. Clone: the tiles window
/// builds each view tile from the window's own (T-208, D-260).
#[derive(Clone, Debug)]
pub struct LoadedConfig {
    pub keymap: Keymap,
    pub targets: [Option<PathBuf>; 9],
    /// Thumbnail-decode pool width (`[perf] thumb_workers`), defaulted + clamped. See [`DEFAULT_THUMB_WORKERS`].
    pub thumb_workers: usize,
    /// Viewer decoded-pixel budget in MiB (`[perf] cache_mb`), defaulted + clamped. See [`DEFAULT_CACHE_MB`].
    pub cache_mb: usize,
    /// Ceiling on one picture's decoded pixels in MiB (`[perf] decode_max_mb`); out of range warns and
    /// falls back to [`DEFAULT_DECODE_MAX_MB`]. [`load`] hands it to [`crate::decode::set_max_mb`].
    pub decode_max_mb: usize,
    /// `[perf] gpu` (default true; T-019, D-106): false = render on the CPU (Mesa lavapipe), no VRAM.
    /// The `--no-gpu` flag sets it for one run.
    pub perf_gpu: bool,
    /// `[perf] renderer` (T-048, D-110): how blik draws on the graphics card. Ignored when `gpu` is
    /// false. None = the build's default: glow with the `video` feature, vulkan without (D-179,
    /// T-117: pictures on glow failed the 5 % bar, so glow is the default only where videos need it).
    pub perf_renderer: Option<Renderer>,
    /// `[perf] thumb_cache` (default false; T-015, D-112): the grid reads and writes the freedesktop
    /// thumbnail cache (`thumb_cache`).
    pub perf_thumb_cache: bool,
    /// Whether the cull digit keys (1-9 move/copy) start ARMED (`[cull] arm_on_start`, default false =
    /// locked). A safety against accidental moves: locked, the digits are a no-op until `c` arms them.
    pub cull_arm_on_start: bool,
    /// Which companion files (.xmp / .json / .txt sidecars, the RAW of a RAW+JPEG pair) travel with an
    /// image on move / copy / trash / undo: `[cull] companions` (default true; false = none) and
    /// `[cull] companion_exts` (default the built-in list, D-056).
    pub cull_companions: crate::fileops::CompanionRule,
    /// `[cull] group_gap_s` (default 3; T-328, D-341 R5): in shift+o's time order, a gap of more than
    /// this many seconds between two pictures starts a new group for ctrl+right / ctrl+left.
    pub cull_group_gap_s: u32,
    /// Folder image sort order (`[view] sort`) + whether reversed (`sort_reverse`); default Name, ascending.
    pub sort: SortKey,
    pub sort_reverse: bool,
    /// `[view] recursive`: a DIRECTORY argument on the command line loads its subfolders too (the `-r`
    /// flag sets it for one run). The tree's Enter stays immediate; shift+Enter loads a subtree.
    pub view_recursive: bool,
    /// `[view] open_folder_recursive` (D-146, default true): File > Open folder... (ctrl+shift+o)
    /// loads the picked folder with its subfolders; false loads only that folder.
    pub open_folder_recursive: bool,
    /// `[advanced] open_folder_limit` (H-63, D-148, default 20000): File > Open folder... refuses a folder
    /// holding more pictures than this, with a line saying why; 0 = no limit.
    pub open_folder_limit: usize,
    /// `[advanced] jpeg_scaled_first_paint` (D-165, default true): a JPEG at least twice the window
    /// paints first from libjpeg-turbo's scaled decode and a zoom brings the full one (D-162); false
    /// decodes every JPEG in full at once. The collage always decodes scaled.
    pub jpeg_scaled_first_paint: bool,
    /// `[view] transparency` (D-083): "checker" (default) paints a checkerboard behind images, so
    /// transparent parts show as transparent; "background" keeps the plain `[colors]` background.
    pub view_checker: bool,
    /// `[clipboard] image_command` / `text_command` (D-081): the argv ctrl+c / ctrl+shift+c pipe
    /// into; `{mime}` becomes the file's MIME type.
    pub clipboard_image: Vec<String>,
    pub clipboard_text: Vec<String>,
    /// `[open_with]` (T-021, D-089): the user's programs, in file order; `e` runs the first.
    pub open_with: Vec<crate::open_with::Entry>,
    /// `[view] fullscreen_fit` (D-082): the scale mode F11 switches to (fit | actual | width |
    /// height | fill, default fit); leaving fullscreen restores the previous one.
    pub view_fullscreen_fit: crate::view::ScaleMode,
    /// `[view] strip_detect` (T-085, D-156, D-177, default true): a tall strip (`view::is_strip`) opens
    /// fitted to the width at its top and scrolls; false = every picture opens as today.
    pub view_strip_detect: bool,
    /// `[view] remember` (default "off"; T-333, D-341 R3): "session" keeps each picture's zoom, pan,
    /// scale mode and view rotation for the session and gives them back on return.
    pub view_remember: bool,
    /// `[view] colour_management` (T-052, D-285, default true): a picture whose embedded profile is not
    /// sRGB is shown converted to sRGB, in the viewer and the grid; false shows every picture as decoded.
    pub view_colour_management: bool,
    /// `[view] wide_colour` (T-460, D-436, default "auto"): a photo's colours past sRGB on a wide screen.
    pub view_wide_colour: WideColour,
    /// `[view] hdr` (T-526, D-439, default "auto" = true): an HDR video or photo as HDR while the screen is in it.
    pub view_hdr: bool,
    /// `[view] picture_strip` (T-483, D-412, default true): a picture's strip, as the pointer moves near
    /// the bottom of the view or over a view tile.
    pub view_picture_strip: bool,
    /// `[view] strip_height` (default 32; T-505, D-429): the strip along the window's bottom, in points.
    pub view_strip_height: usize,
    /// `[view] strip_neighbour_preview` (D-412, default false): the previous and the next picture on a plate
    /// while the pointer is on the strip's `<` or `>`.
    pub view_strip_neighbour_preview: bool,
    /// `[view] loupe` (T-461, D-414, default "both"): which forms the loupe's key steps through.
    pub view_loupe: Loupe,
    /// `[view] list_end` (T-458, D-413, default "folder"): next on the last file, pressed twice.
    pub view_list_end: ListEnd,
    /// Slideshow auto-advance interval in seconds (`[view] slideshow_secs`, default 4).
    pub slideshow_secs: f32,
    /// Whether the slideshow wraps from the last image to the first (`[view] slideshow_loop`, default true)
    /// or stops there.
    pub slideshow_loop: bool,
    /// Which fields the `i` info overlay shows, in order (`[info] fields`); default [`default_info_fields`].
    pub info_fields: Vec<InfoField>,
    /// The second `i`, the full view (`[info] full_fields`, T-106); default
    /// [`default_full_info_fields`].
    pub info_full_fields: Vec<InfoField>,
    /// `[info] shows` (default full; T-506, D-425): the panels `i` steps through on a picture.
    pub info_shows: InfoShows,
    /// The same on a video (`[info] video_fields`, T-211); default [`default_video_info_fields`].
    pub video_info_fields: Vec<VideoInfoField>,
    /// Whether a plain left / right click in the viewer goes next / prev (`[mouse] click_navigates`, default
    /// true). Drag-to-pan, wheel-zoom and middle-click fit are always on.
    pub mouse_click_navigates: bool,
    /// `[tree]` (v0.5): per-folder image counts on, dot-folders shown, panel width in points, panel shown
    /// at start, recent-folder memory size (0 = off).
    pub tree_counts: bool,
    pub tree_show_hidden: bool,
    pub tree_width: usize,
    pub tree_open_on_start: bool,
    pub tree_recent: usize,
    /// `[tree] start` and `count_below` (T-515, D-420): what the first rows are, and whether a closed folder
    /// without pictures says how many lie below it.
    pub tree_start: crate::tree::Start,
    pub tree_count_below: bool,
    /// `[session]` (T-012, D-088): resume where the viewer was (bare `blik` = the last folder + file,
    /// `blik DIR` = DIR's last file) and how many folders to remember; `resume = false` reads and
    /// writes no session file.
    pub session_resume: bool,
    pub session_remember: usize,
    /// `[files] watch` (T-326, D-349; default true): the list follows its folder (pictures that
    /// appear join, files that go away leave); a folder on an event-less mount is not watched.
    pub files_watch: bool,
    /// `[log] events` (T-399, D-380, DESIGN 43): blik's event log of numbers and fixed words in
    /// `state_dir()/events.log`; the default is [`LOG_EVENTS_DEFAULT`] (on in a development version).
    pub log_events: bool,
    /// `[edit] rotate_keeps_mtime` (v0.6, default true): a rotate/flip write-back restores the file's
    /// original mtime (the photo did not really change; date-sorted folders keep their order). Applies
    /// to the lossy JPEG fallback too (owner ruling 2026-09-22: one mental model per operation). Later
    /// structural edits that alter content (crop/resize) always update the mtime - no key.
    pub edit_rotate_keeps_mtime: bool,
    /// `[edit] jpeg_lossy_fallback` (default true): when a JPEG cannot be rotated losslessly (edges not
    /// MCU-aligned), warn and - on a second press - decode + rotate + re-encode. `false` = refuse
    /// outright (the pre-2026-09-22 policy).
    pub edit_jpeg_lossy_fallback: bool,
    /// `[edit] jpeg_fallback_quality` (1-100, default 95): re-encode quality of that lossy fallback.
    pub edit_jpeg_fallback_quality: u8,
    /// `[edit] crop_aspect_ratios` (T-004): the W:H ratios Shift snaps a crop to (each also as H:W);
    /// default [`DEFAULT_CROP_ASPECTS`]; empty = Shift does not snap.
    pub edit_crop_aspects: Vec<(u32, u32)>,
    /// `[edit] crop_thirds` (D-427, default true): lines at the thirds of the crop's frame.
    pub edit_crop_thirds: bool,
    /// `[edit] undo` (trash | memory | off, default trash): where a crop or lossy re-encode keeps the
    /// original so `u` can bring it back (D-048, D-053).
    pub edit_undo: crate::edit_undo::UndoMode,
    /// `[edit] undo_memory_mb` (1-65536, default 512): the largest file memory mode will hold; a
    /// bigger one refuses the edit.
    pub edit_undo_memory_mb: usize,
    /// `[undo] depth` (1-1000, default 100): how many actions `u` can walk back (D-061).
    pub undo_depth: usize,
    /// `[ui] chrome` (T-062, D-124; default minimal): the menu bar and the toolbar.
    pub ui_chrome: crate::chrome::Chrome,
    /// `[ui] picker_path_line` (D-149, default true): File > Open... and Open folder... open the picker
    /// with its path line ready to type; false = the picker's own look (a small edit button, `/`).
    pub ui_picker_path_line: bool,
    /// `[plugins] http` (default true when compiled in; D-128, T-064): false = URL pictures refuse.
    pub plugins_http: bool,
    /// `[plugins] ipc` (default true when compiled in; D-128, T-066): false = `--input-ipc-server` and
    /// `[ipc] server` refuse.
    pub plugins_ipc: bool,
    /// `[plugins] wasm` (default true when compiled in; T-090, D-167): false = no WASM plugin runs.
    pub plugins_wasm: bool,
    /// `[plugins] histogram` (default true; T-098): the RGB histogram in the `i` info overlay.
    pub plugins_histogram: bool,
    /// `[plugins] shake` (default true; T-100): the "shake risk" line in the `i` info overlay.
    pub plugins_shake: bool,
    /// `[plugins] tilt` (default true; T-099): the "tilted 2.3 degrees" hint in the `i` info overlay.
    pub plugins_tilt: bool,
    /// `[plugins] phone` (default true; T-095): the "phone processing: Google (HDR+ ...)" line in
    /// the `i` info overlay.
    pub plugins_phone: bool,
    /// `[plugins] genre` (default true; T-094, D-272): `blik rename`'s `{genre}` token; off refuses it.
    pub plugins_genre: bool,
    /// `[plugins] colours` (default true; T-103): five dominant-colour swatches in the `i` overlay.
    pub plugins_colours: bool,
    /// `[plugins] screenshot` (default true; T-102): "looks like a screenshot" in the `i` overlay.
    pub plugins_screenshot: bool,
    /// `[plugins] xmp` (default true; T-096): the rating and label of an `<image>.xmp` sidecar in
    /// the `i` overlay (built in, no WASM).
    pub plugins_xmp: bool,
    /// `[plugins] lut` (default true; T-093): `lut_next` (shift+l) previews the `luts/*.cube` LUTs.
    pub plugins_lut: bool,
    /// `[plugins] peaking` (default true; T-092): `peaking_toggle` (shift+f) marks in-focus edges and
    /// clipped highlights / shadows over the shown picture.
    pub plugins_peaking: bool,
    /// `[plugins] assess` (default true; T-091): sharpness, exposure and noise numbers in the `i`
    /// overlay (Luminary's, D-161, D-252).
    pub plugins_assess: bool,
    /// `[plugins] brisque` (default true; T-199, D-287): OpenCV's BRISQUE score in the `i` overlay.
    pub plugins_brisque: bool,
    /// `[plugins] video` (default true when compiled in; T-116, D-180): false = lists hold no videos.
    pub plugins_video: bool,
    /// `[video] at_end` (default next; T-124, D-184): what a video's end does.
    pub video_at_end: VideoEnd,
    /// `[video] single_ui` (default blik; T-495, D-419): whose controls a single video has, and whether the
    /// config names it: without it, mpv scripts that no longer run are said (T-504).
    pub video_single_ui: SingleUi,
    pub video_single_ui_named: bool,
    /// `[video] hint` (default once; T-128, D-245): true = the first video of each list shows mpv's
    /// keys on one line; false ("help") = only `?` lists them.
    pub video_hint_once: bool,
    /// `[video] tiles` (1 ..= 9, default 6; T-161, D-226): the most tiles that open.
    pub video_tiles: usize,
    /// `[video] tiles_layout` (default grid; T-161, D-226): how the tiles are laid out.
    pub video_tiles_layout: crate::collage::Layout,
    /// `[video] tile_sound` (default focused; D-210): which tiles play their sound.
    pub video_tile_sound: TileSound,
    /// `[video] tile_focus` (default pointer; T-271, D-313): whether the pointer moving into a tile
    /// focuses it, or only a click (and the keys) does.
    pub video_tile_focus: TileFocus,
    /// `[video] tile_fill` (default "pause"; T-226, D-276): a filled tile pauses and mutes the others.
    pub video_tile_fill_pause: bool,
    /// `[video] clip_framedrop` (default "no"; T-217, D-296): mpv's `framedrop` on clip screens' cores;
    /// "no" shows a late frame late instead of skipping it, "vo" is mpv's own default.
    pub video_clip_framedrop: &'static str,
    /// `[video] clip_back_frames_mib` (default 512, 0 = off; T-266, D-308): the video memory clip
    /// screens' tiles share for the frames they keep, so a step back to one shows it at once.
    pub video_clip_back_frames_mib: usize,
    /// `[video] tile_outline_secs` (default 0 = always shown; T-344, D-336): the tiles' focus outline
    /// hides after this many seconds without a focus change, a key or a pointer move.
    pub video_tile_outline_secs: f32,
    /// `[video] tiles_bar` (default bottom; T-364, D-358): the tiles window's bar, a strip of its own at
    /// that edge, or off.
    pub video_tiles_bar: TilesBar,
    /// `[video] tiles_close_all_confirm` (default true; T-388, D-375): close every tile asks on the
    /// status plate first; false closes at once.
    pub video_tiles_close_all_confirm: bool,
    /// `[video] tiles_bar_hide_secs` (default 3; T-391, D-371): above 0 the tiles take the whole window
    /// and the bar is drawn over their edge, hidden that many seconds after the pointer leaves it;
    /// 0 keeps it a strip of its own, always shown.
    pub video_tiles_bar_hide_secs: f32,
    /// `[grid] video_slideshow` (default selected; T-139, D-224): which video cell flips through
    /// its keyframes.
    pub grid_video_slideshow: GridSlideshow,
    /// `[grid] cell` (default 160; T-307, D-324): the grid's cell side in points at start, inside
    /// [`GRID_CELL_RANGE`]; out of range warns and keeps the default.
    pub grid_cell: usize,
    /// `[grid] stars` (default true; T-330, D-341 R2): a cell with a sidecar rating of 1 .. 5
    /// shows a star and the number.
    pub grid_stars: bool,
    /// `[grid] shape` (default folder; T-512, T-513, D-421): `rows` fills each row to the edge with every
    /// picture in its own shape; `folder` gives all cells the folder's.
    pub grid_rows: bool,
    /// `[grid] names` (default false; T-514, D-422): the names under the pictures from the start; shift+n
    /// switches them.
    pub grid_names: bool,
    /// `[grid] name_format` (default `{name}`): what stands there.
    pub grid_name_format: crate::cell_name::Format,
    /// `[grid] line` (default true): the line below the grid.
    pub grid_line: bool,
    /// `[grid] bursts` (default line; T-463, D-424): how pictures taken right after each other show.
    pub grid_bursts: crate::burst::Show,
    /// `[grid] burst_gap_s` (default 1): the most seconds between two of them.
    pub grid_burst_gap_s: u32,
    /// `[ipc] server = "auto"` (T-066, D-132; default "off"): every start opens a socket at
    /// `$XDG_RUNTIME_DIR/blik/blik-<pid>.sock` without the flag.
    pub ipc_server_auto: bool,
    /// `[http] max_mb` (1-4096, default 200; D-134): the largest picture a URL may send.
    pub http_max_mb: usize,
    /// `[batch]` (v0.7, D-069): defaults of `blik shrink` / `blik convert`.
    pub batch: BatchConfig,
    /// `[sheet]` (T-047, D-099): `blik sheet`'s theme and colours.
    pub sheet: SheetConfig,
    /// `[collage]` (T-065, D-133, D-141): pictures per page, the layout cycle, the slideshow mode.
    pub collage: CollageConfig,
    /// `[view] slideshow_*` beyond the interval and the loop (T-065, D-138, D-141).
    pub slideshow: SlideshowConfig,
    /// `[organize] rename_pattern` (D-074): `blik rename`'s name pattern.
    pub organize_rename_pattern: String,
    /// `[organize] folder_pattern` (D-074): `blik datefolders`' folder pattern.
    pub organize_folder_pattern: String,
    /// The theme's palette with `[colors]` over it (v0.5.1, T-310).
    pub palette: Palette,
    /// `[ui] theme` (T-310): the theme's name and where it came from (`shipped` or its file).
    pub theme: String,
    pub theme_source: String,
    /// The folder of the owner's own themes (T-494): `themes/` beside the config file, there or not.
    pub themes_dir: Option<PathBuf>,
    /// The roles `[colors]` set over the theme, in the palette's order.
    pub colors_over: Vec<String>,
    /// Rule 32's errors (T-355, D-340): each names the file, the line and the key; any one stops the
    /// start ([`LoadedConfig::stop_report`]).
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub path: Option<PathBuf>,
}

/// An empty target table (no slots bound).
fn no_targets() -> [Option<PathBuf>; 9] {
    std::array::from_fn(|_| None)
}

impl LoadedConfig {
    /// What stops the start (rule 32, T-355, D-340): the errors, one a line, and what to do; None
    /// when the config holds none.
    pub fn stop_report(&self) -> Option<String> {
        if self.errors.is_empty() {
            return None;
        }
        let file = self
            .path
            .as_ref()
            .map_or("the config file".to_string(), |p| p.display().to_string());
        Some(format!(
            "{}\nblik: {} error(s) in {file} - blik does not start until they are fixed \
             (`blik --config /dev/null` starts with the built-in defaults)",
            self.errors.join("\n"),
            self.errors.len()
        ))
    }

    /// The built-in defaults - exactly what blik runs on with no config file.
    fn builtin() -> Self {
        LoadedConfig {
            keymap: Keymap::defaults(),
            targets: no_targets(),
            thumb_workers: DEFAULT_THUMB_WORKERS,
            cache_mb: DEFAULT_CACHE_MB,
            decode_max_mb: DEFAULT_DECODE_MAX_MB,
            perf_gpu: true,
            perf_renderer: None,
            perf_thumb_cache: false,
            cull_arm_on_start: false,
            cull_companions: crate::fileops::CompanionRule::builtin(),
            cull_group_gap_s: DEFAULT_GROUP_GAP_S,
            sort: SortKey::Natural,
            sort_reverse: false,
            view_recursive: false,
            open_folder_recursive: true,
            open_folder_limit: DEFAULT_OPEN_FOLDER_LIMIT,
            jpeg_scaled_first_paint: true,
            view_checker: true,
            clipboard_image: crate::clipboard::DEFAULT_IMAGE_COMMAND
                .iter()
                .map(|s| s.to_string())
                .collect(),
            clipboard_text: crate::clipboard::DEFAULT_TEXT_COMMAND
                .iter()
                .map(|s| s.to_string())
                .collect(),
            open_with: Vec::new(),
            view_fullscreen_fit: crate::view::ScaleMode::Fit,
            view_strip_detect: true,
            view_remember: false,
            view_colour_management: true,
            view_wide_colour: WideColour::Auto,
            view_hdr: true,
            view_picture_strip: true,
            view_strip_height: DEFAULT_STRIP_HEIGHT,
            view_strip_neighbour_preview: false,
            view_loupe: Loupe::Both,
            view_list_end: ListEnd::Folder,
            slideshow_secs: DEFAULT_SLIDESHOW_SECS,
            slideshow_loop: true,
            info_fields: default_info_fields(),
            info_full_fields: default_full_info_fields(),
            info_shows: InfoShows::Full,
            video_info_fields: default_video_info_fields(),
            mouse_click_navigates: true,
            tree_counts: true,
            tree_show_hidden: false,
            tree_width: DEFAULT_TREE_WIDTH,
            tree_open_on_start: false,
            tree_recent: DEFAULT_TREE_RECENT,
            tree_start: crate::tree::Start::default(),
            tree_count_below: false,
            session_resume: true,
            session_remember: DEFAULT_SESSION_REMEMBER,
            files_watch: true,
            log_events: LOG_EVENTS_DEFAULT,
            edit_rotate_keeps_mtime: true,
            edit_jpeg_lossy_fallback: true,
            edit_jpeg_fallback_quality: crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY,
            edit_crop_aspects: DEFAULT_CROP_ASPECTS.to_vec(),
            edit_crop_thirds: true,
            edit_undo: crate::edit_undo::UndoMode::Trash,
            edit_undo_memory_mb: crate::edit_undo::DEFAULT_UNDO_MEMORY_MB,
            undo_depth: crate::history::DEFAULT_UNDO_DEPTH,
            plugins_http: true,
            plugins_wasm: true,
            plugins_histogram: true,
            plugins_shake: true,
            plugins_tilt: true,
            plugins_phone: true,
            plugins_genre: true,
            plugins_colours: true,
            plugins_screenshot: true,
            plugins_xmp: true,
            plugins_lut: true,
            plugins_peaking: true,
            plugins_assess: true,
            plugins_brisque: true,
            plugins_video: true,
            video_at_end: VideoEnd::Next,
            video_single_ui: SingleUi::Blik,
            video_single_ui_named: false,
            video_hint_once: true,
            video_tiles: crate::tiles::DEFAULT_TILES,
            video_tiles_layout: crate::collage::Layout::Grid,
            video_tile_sound: TileSound::Focused,
            video_tile_focus: TileFocus::Pointer,
            video_tile_fill_pause: true,
            video_clip_framedrop: "no",
            video_clip_back_frames_mib: DEFAULT_CLIP_BACK_FRAMES_MIB,
            video_tile_outline_secs: 0.0,
            video_tiles_bar: TilesBar::Bottom,
            video_tiles_close_all_confirm: true,
            video_tiles_bar_hide_secs: 3.0,
            grid_video_slideshow: GridSlideshow::Selected,
            grid_cell: DEFAULT_GRID_CELL,
            grid_stars: true,
            grid_rows: false,
            grid_names: false,
            grid_name_format: crate::cell_name::Format::default(),
            grid_line: true,
            grid_bursts: crate::burst::Show::Line,
            grid_burst_gap_s: 1,
            plugins_ipc: true,
            ipc_server_auto: false,
            ui_chrome: crate::chrome::Chrome::Minimal,
            ui_picker_path_line: true,
            http_max_mb: crate::source::HTTP_MAX_MB_DEFAULT as usize,
            batch: BatchConfig::default(),
            sheet: SheetConfig::default(),
            collage: CollageConfig::default(),
            slideshow: SlideshowConfig::default(),
            organize_rename_pattern: crate::organize::DEFAULT_RENAME_PATTERN.to_string(),
            organize_folder_pattern: crate::organize::DEFAULT_FOLDER_PATTERN.to_string(),
            palette: Palette::default(),
            theme: DEFAULT_THEME.to_string(),
            theme_source: "shipped".to_string(),
            themes_dir: None,
            colors_over: Vec::new(),
            errors: Vec::new(),
            warnings: Vec::new(),
            path: None,
        }
    }
}

/// Load config from `explicit` if given, else the default path. Missing default file = silent + defaults;
/// missing explicit file = a warning; a broken file = warnings + defaults. NEVER an error (a viewer must
/// open). Also sets the process's decode ceiling (`[perf] decode_max_mb`, D-202) and colour management
/// (`[view] colour_management`, D-285), so no caller forgets them.
pub fn load(explicit: Option<&Path>) -> LoadedConfig {
    let cfg = read_config(explicit);
    crate::decode::set_max_mb(cfg.decode_max_mb);
    crate::colour::set_enabled(cfg.view_colour_management);
    cfg
}

fn read_config(explicit: Option<&Path>) -> LoadedConfig {
    let path = match explicit {
        Some(p) => Some(p.to_path_buf()),
        None => config_file(),
    };
    let Some(path) = path else {
        return LoadedConfig::builtin();
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            let mut cfg = LoadedConfig::builtin();
            cfg.themes_dir = path.parent().map(|d| d.join("themes"));
            if explicit.is_some() {
                cfg.warnings
                    .push(format!("config: cannot read {}: {e}", path.display()));
            }
            return cfg;
        }
    };
    let themes = path.parent().map(|d| d.join("themes"));
    let mut cfg = parse_in(&text, &path.display().to_string(), themes.as_deref());
    cfg.themes_dir = themes;
    cfg.path = Some(path);
    cfg
}

/// The runtime targets state file: `<state dir>/targets.toml` (the state dir resolves like
/// [`state_dir`]). Written only when the user chooses "save" in the exit prompt after setting a target
/// from the tree (v0.5); loaded OVER the config `[targets]` slot by slot (DESIGN sec 5 Cull).
pub fn targets_state_file() -> Option<PathBuf> {
    state_dir().map(|d| d.join("targets.toml"))
}

/// Overlay the saved runtime targets (if the state file exists) onto `targets`: a slot set in the file
/// wins, an unset slot keeps the config value. A broken file warns and changes nothing.
pub fn overlay_targets_state(targets: &mut [Option<PathBuf>; 9], warnings: &mut Vec<String>) {
    if let Some(file) = targets_state_file() {
        overlay_targets_from(&file, targets, warnings);
    }
}

fn overlay_targets_from(
    file: &Path,
    targets: &mut [Option<PathBuf>; 9],
    warnings: &mut Vec<String>,
) {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return,
        Err(e) => {
            warnings.push(format!("state: cannot read {}: {e}", file.display()));
            return;
        }
    };
    let table: toml::Table = match toml::from_str(&text) {
        Ok(t) => t,
        Err(e) => {
            warnings.push(format!(
                "state: {} is not valid TOML ({e}) - saved targets ignored",
                file.display()
            ));
            return;
        }
    };
    let label = file.display().to_string();
    let saved = targets_from_toml(&table, &label, warnings);
    for (slot, value) in targets.iter_mut().zip(saved) {
        if value.is_some() {
            *slot = value;
        }
    }
}

/// Write the runtime targets to the state file (the exit prompt's "save"). Creates the state dir; writes
/// a temporary file beside it and renames it into place, so a crash mid-write never leaves a torn file.
/// Returns the path written.
pub fn save_targets_state(targets: &[Option<PathBuf>; 9]) -> Result<PathBuf, String> {
    let file = targets_state_file().ok_or("no state directory (HOME unset?)")?;
    save_targets_to(&file, targets)?;
    Ok(file)
}

fn save_targets_to(file: &Path, targets: &[Option<PathBuf>; 9]) -> Result<(), String> {
    let mut slots = toml::Table::new();
    for (i, t) in targets.iter().enumerate() {
        if let Some(p) = t {
            slots.insert(
                (i + 1).to_string(),
                toml::Value::String(p.to_string_lossy().into_owned()),
            );
        }
    }
    let mut root = toml::Table::new();
    root.insert("targets".to_string(), toml::Value::Table(slots));
    let body = format!(
        "# blik runtime cull targets (saved from the tree panel; loaded over the config [targets]).\n{}",
        toml::to_string(&root).map_err(|e| e.to_string())?
    );
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    }
    let tmp = file.with_extension("toml.tmp");
    std::fs::write(&tmp, body).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("rename to {}: {e}", file.display()))
}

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
    fn holds(self, v: &toml::Value) -> bool {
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

    fn words(self) -> &'static str {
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
fn kind_of(v: &toml::Value) -> &'static str {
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
const RETIRED: &[(&str, &str, &str, &str)] = &[(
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
            ("slideshow_progress", Kind::Str),
            ("slideshow_progress_px", Kind::Int),
            ("slideshow_progress_color", Kind::Str),
            ("slideshow_hover_pause", Kind::Bool),
            ("transparency", Kind::Str),
            ("fullscreen_fit", Kind::Str),
            ("strip_detect", Kind::Bool),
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

/// Parse a config TOML text (overlaid on the built-in defaults) into a `LoadedConfig`. The text is parsed
/// ONCE and every section reads the same table. Rule 32 (T-355, D-340): a syntax error, a duplicate key,
/// a key or table blik never read, or a value of the wrong kind is an ERROR naming the file, the line and
/// the key, and the caller stops the start ([`LoadedConfig::stop_report`]); a key an older blik read
/// ([`RETIRED`]) warns; a value of the right kind blik cannot use warns and keeps the default.
pub fn parse(text: &str, label: &str) -> LoadedConfig {
    parse_in(text, label, None)
}

/// [`parse`] with the folder a user's themes live in (`<config dir>/themes`, T-310); `None` finds
/// the shipped themes only.
pub fn parse_in(text: &str, label: &str, themes: Option<&Path>) -> LoadedConfig {
    let mut cfg = LoadedConfig::builtin();
    let table: toml::Table = match toml::from_str(text) {
        Ok(t) => t,
        Err(e) => {
            // a duplicate key is a parse error too: its message names the key, the span its line
            let line = e
                .span()
                .and_then(|s| text.get(..s.start))
                .map(|before| before.matches('\n').count() + 1);
            let at = line.map_or(String::new(), |n| format!(":{n}"));
            cfg.errors
                .push(format!("config: {label}{at}: {}", e.message().trim()));
            return cfg;
        }
    };
    let (errors, retired) = strict_check(text, &table, label, RETIRED);
    cfg.errors = errors;
    let w = &mut cfg.warnings;
    w.extend(retired);
    w.extend(apply_keys(&mut cfg.keymap, &table, label));
    cfg.targets = targets_from_toml(&table, label, w);
    cfg.thumb_workers = perf_thumb_workers(&table, label, w);
    cfg.cache_mb = perf_integer(
        &table,
        "cache_mb",
        &CACHE_MB_RANGE,
        DEFAULT_CACHE_MB,
        label,
        w,
    );
    cfg.decode_max_mb = perf_integer(
        &table,
        "decode_max_mb",
        &DECODE_MAX_MB_RANGE,
        DEFAULT_DECODE_MAX_MB,
        label,
        w,
    );
    cfg.perf_gpu = section_bool(&table, "perf", "gpu", true, label, w);
    cfg.perf_renderer = perf_renderer_from_toml(&table, label, w);
    cfg.perf_thumb_cache = section_bool(&table, "perf", "thumb_cache", false, label, w);
    cfg.cull_arm_on_start = section_bool(&table, "cull", "arm_on_start", false, label, w);
    cfg.cull_companions = if section_bool(&table, "cull", "companions", true, label, w) {
        companion_rule_from_toml(&table, label, w)
    } else {
        crate::fileops::CompanionRule::none()
    };
    // a day at most: a longer pause is another day's shooting, which a folder already splits
    cfg.cull_group_gap_s = section_integer(
        &table,
        "cull",
        "group_gap_s",
        &(0..=86_400),
        DEFAULT_GROUP_GAP_S as usize,
        label,
        w,
    ) as u32;
    let (sort, sort_reverse) = view_sort_from_toml(&table, label, w);
    cfg.sort = sort;
    cfg.sort_reverse = sort_reverse;
    cfg.view_recursive = section_bool(&table, "view", "recursive", false, label, w);
    cfg.open_folder_recursive =
        section_bool(&table, "view", "open_folder_recursive", true, label, w);
    cfg.open_folder_limit = section_integer(
        &table,
        "advanced",
        "open_folder_limit",
        &(0..=100_000_000),
        DEFAULT_OPEN_FOLDER_LIMIT,
        label,
        w,
    );
    cfg.jpeg_scaled_first_paint = section_bool(
        &table,
        "advanced",
        "jpeg_scaled_first_paint",
        true,
        label,
        w,
    );
    cfg.slideshow_secs = view_slideshow_secs(&table, label, w);
    cfg.collage = collage_from_toml(&table, label, w);
    cfg.slideshow = slideshow_from_toml(&table, label, w);
    cfg.view_checker = section_choice(
        &table,
        "view",
        "transparency",
        &["checker", "background"],
        "checker",
        label,
        w,
    ) == "checker";
    cfg.clipboard_image = argv_from_toml(
        &table,
        "clipboard",
        "image_command",
        &crate::clipboard::DEFAULT_IMAGE_COMMAND,
        label,
        w,
    );
    cfg.clipboard_text = argv_from_toml(
        &table,
        "clipboard",
        "text_command",
        &crate::clipboard::DEFAULT_TEXT_COMMAND,
        label,
        w,
    );
    if let Some(v) = table.get("open_with") {
        cfg.open_with = crate::open_with::parse_config(v, label, w);
    }
    cfg.view_strip_detect = section_bool(&table, "view", "strip_detect", true, label, w);
    cfg.view_remember = section_choice(
        &table,
        "view",
        "remember",
        &["off", "session"],
        "off",
        label,
        w,
    ) == "session";
    cfg.view_colour_management = section_bool(&table, "view", "colour_management", true, label, w);
    let wides = &["auto", "on", "off"];
    cfg.view_wide_colour =
        match section_choice(&table, "view", "wide_colour", wides, "auto", label, w) {
            "on" => WideColour::On,
            "off" => WideColour::Off,
            _ => WideColour::Auto,
        };
    let hdrs = &["auto", "off"];
    cfg.view_hdr = section_choice(&table, "view", "hdr", hdrs, "auto", label, w) == "auto";
    cfg.view_picture_strip = section_bool(&table, "view", "picture_strip", true, label, w);
    cfg.view_strip_height = section_integer(
        &table,
        "view",
        "strip_height",
        &(24..=64),
        DEFAULT_STRIP_HEIGHT,
        label,
        w,
    );
    cfg.view_strip_neighbour_preview =
        section_bool(&table, "view", "strip_neighbour_preview", false, label, w);
    let ends = &["folder", "first", "stop"];
    cfg.view_list_end = match section_choice(&table, "view", "list_end", ends, "folder", label, w) {
        "first" => ListEnd::First,
        "stop" => ListEnd::Stop,
        _ => ListEnd::Folder,
    };
    let loupes = &["both", "panel", "lens"];
    cfg.view_loupe = match section_choice(&table, "view", "loupe", loupes, "both", label, w) {
        "panel" => Loupe::Panel,
        "lens" => Loupe::Lens,
        _ => Loupe::Both,
    };
    cfg.view_fullscreen_fit = {
        use crate::view::ScaleMode as S;
        match section_choice(
            &table,
            "view",
            "fullscreen_fit",
            &["fit", "actual", "width", "height", "fill"],
            "fit",
            label,
            w,
        ) {
            "actual" => S::Actual,
            "width" => S::Width,
            "height" => S::Height,
            "fill" => S::Fill,
            _ => S::Fit,
        }
    };
    cfg.slideshow_loop = section_bool(&table, "view", "slideshow_loop", true, label, w);
    cfg.info_fields = info_fields_from_toml(&table, label, w);
    cfg.info_full_fields =
        field_list_from_toml(&table, "full_fields", default_full_info_fields, label, w);
    let shows = &["full", "short", "both"];
    cfg.info_shows = match section_choice(&table, "info", "shows", shows, "full", label, w) {
        "short" => InfoShows::Short,
        "both" => InfoShows::Both,
        _ => InfoShows::Full,
    };
    cfg.video_info_fields =
        field_list_from_toml(&table, "video_fields", default_video_info_fields, label, w);
    cfg.mouse_click_navigates = section_bool(&table, "mouse", "click_navigates", true, label, w);
    cfg.tree_counts = section_bool(&table, "tree", "counts", true, label, w);
    cfg.tree_show_hidden = section_bool(&table, "tree", "show_hidden", false, label, w);
    cfg.tree_width = section_integer(
        &table,
        "tree",
        "width",
        &TREE_WIDTH_RANGE,
        DEFAULT_TREE_WIDTH,
        label,
        w,
    );
    cfg.tree_open_on_start = section_bool(&table, "tree", "open_on_start", false, label, w);
    let starts = &["places", "root", "folder"];
    cfg.tree_start = match section_choice(&table, "tree", "start", starts, "places", label, w) {
        "root" => crate::tree::Start::Root,
        "folder" => crate::tree::Start::Folder,
        _ => crate::tree::Start::Places,
    };
    cfg.tree_count_below = section_bool(&table, "tree", "count_below", false, label, w);
    cfg.tree_recent = section_integer(
        &table,
        "tree",
        "recent",
        &TREE_RECENT_RANGE,
        DEFAULT_TREE_RECENT,
        label,
        w,
    );
    cfg.session_resume = section_bool(&table, "session", "resume", true, label, w);
    cfg.files_watch = section_bool(&table, "files", "watch", true, label, w);
    cfg.log_events = section_bool(&table, "log", "events", LOG_EVENTS_DEFAULT, label, w);
    cfg.session_remember = section_integer(
        &table,
        "session",
        "remember",
        &SESSION_REMEMBER_RANGE,
        DEFAULT_SESSION_REMEMBER,
        label,
        w,
    );
    cfg.edit_rotate_keeps_mtime =
        section_bool(&table, "edit", "rotate_keeps_mtime", true, label, w);
    cfg.edit_jpeg_lossy_fallback =
        section_bool(&table, "edit", "jpeg_lossy_fallback", true, label, w);
    cfg.edit_jpeg_fallback_quality = section_integer(
        &table,
        "edit",
        "jpeg_fallback_quality",
        &(1..=100),
        crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY as usize,
        label,
        w,
    ) as u8;
    cfg.edit_crop_aspects = crop_aspects_from_toml(&table, label, w);
    cfg.edit_crop_thirds = section_bool(&table, "edit", "crop_thirds", true, label, w);
    cfg.edit_undo = edit_undo_from_toml(&table, label, w);
    cfg.edit_undo_memory_mb = section_integer(
        &table,
        "edit",
        "undo_memory_mb",
        &(1..=65536),
        crate::edit_undo::DEFAULT_UNDO_MEMORY_MB,
        label,
        w,
    );
    cfg.undo_depth = section_integer(
        &table,
        "undo",
        "depth",
        &(1..=1000),
        crate::history::DEFAULT_UNDO_DEPTH,
        label,
        w,
    );
    cfg.ui_chrome = crate::chrome::Chrome::from_name(section_choice(
        &table,
        "ui",
        "chrome",
        &["minimal", "menus", "toolbar", "full"],
        "minimal",
        label,
        w,
    ))
    .unwrap_or_default();
    cfg.ui_picker_path_line = section_bool(&table, "ui", "picker_path_line", true, label, w);
    cfg.plugins_http = section_bool(&table, "plugins", "http", true, label, w);
    cfg.plugins_ipc = section_bool(&table, "plugins", "ipc", true, label, w);
    cfg.plugins_wasm = section_bool(&table, "plugins", "wasm", true, label, w);
    cfg.plugins_histogram = section_bool(&table, "plugins", "histogram", true, label, w);
    cfg.plugins_shake = section_bool(&table, "plugins", "shake", true, label, w);
    cfg.plugins_tilt = section_bool(&table, "plugins", "tilt", true, label, w);
    cfg.plugins_phone = section_bool(&table, "plugins", "phone", true, label, w);
    cfg.plugins_genre = section_bool(&table, "plugins", "genre", true, label, w);
    cfg.plugins_colours = section_bool(&table, "plugins", "colours", true, label, w);
    cfg.plugins_screenshot = section_bool(&table, "plugins", "screenshot", true, label, w);
    cfg.plugins_xmp = section_bool(&table, "plugins", "xmp", true, label, w);
    cfg.plugins_lut = section_bool(&table, "plugins", "lut", true, label, w);
    cfg.plugins_peaking = section_bool(&table, "plugins", "peaking", true, label, w);
    cfg.plugins_assess = section_bool(&table, "plugins", "assess", true, label, w);
    cfg.plugins_brisque = section_bool(&table, "plugins", "brisque", true, label, w);
    cfg.plugins_video = section_bool(&table, "plugins", "video", true, label, w);
    cfg.video_at_end = video_at_end_from_toml(&table, label, w);
    let uis = &["blik", "uosc"];
    cfg.video_single_ui = match section_choice(&table, "video", "single_ui", uis, "blik", label, w)
    {
        "uosc" => SingleUi::Uosc,
        _ => SingleUi::Blik,
    };
    cfg.video_single_ui_named = table
        .get("video")
        .and_then(|v| v.get("single_ui"))
        .is_some();
    cfg.video_hint_once =
        section_choice(&table, "video", "hint", &["once", "help"], "once", label, w) == "once";
    cfg.video_tiles = section_integer(
        &table,
        "video",
        "tiles",
        &(1..=crate::tiles::MOST as i64),
        crate::tiles::DEFAULT_TILES,
        label,
        w,
    );
    // grid, centre, best (T-170, D-229)
    cfg.video_tiles_layout = crate::collage::Layout::from_name(section_choice(
        &table,
        "video",
        "tiles_layout",
        &crate::collage::Layout::TILES.map(crate::collage::Layout::name),
        "grid",
        label,
        w,
    ))
    .unwrap_or(crate::collage::Layout::Grid);
    cfg.video_tile_sound = TileSound::from_name(section_choice(
        &table,
        "video",
        "tile_sound",
        &TileSound::NAMES,
        "focused",
        label,
        w,
    ))
    .unwrap_or(TileSound::Focused);
    cfg.video_tile_focus = TileFocus::from_name(section_choice(
        &table,
        "video",
        "tile_focus",
        &TileFocus::NAMES,
        "pointer",
        label,
        w,
    ))
    .unwrap_or(TileFocus::Pointer);
    cfg.video_tile_fill_pause = section_choice(
        &table,
        "video",
        "tile_fill",
        &["pause", "play"],
        "pause",
        label,
        w,
    ) == "pause";
    cfg.video_clip_framedrop = if section_choice(
        &table,
        "video",
        "clip_framedrop",
        &["no", "vo"],
        "no",
        label,
        w,
    ) == "vo"
    {
        "vo"
    } else {
        "no"
    };
    cfg.video_clip_back_frames_mib = section_integer(
        &table,
        "video",
        "clip_back_frames_mib",
        &CLIP_BACK_FRAMES_MIB_RANGE,
        DEFAULT_CLIP_BACK_FRAMES_MIB,
        label,
        w,
    );
    // T-344 (D-336): 0 keeps the outline; a day is a sanity cap
    cfg.video_tile_outline_secs = section_float(
        &table,
        "video",
        "tile_outline_secs",
        0.0..=86_400.0,
        0.0,
        label,
        w,
    );
    cfg.video_tiles_bar = TilesBar::from_name(section_choice(
        &table,
        "video",
        "tiles_bar",
        &TilesBar::NAMES,
        "bottom",
        label,
        w,
    ))
    .unwrap_or(TilesBar::Bottom);
    cfg.video_tiles_close_all_confirm =
        section_bool(&table, "video", "tiles_close_all_confirm", true, label, w);
    // T-391 (D-371): 0 keeps the strip of its own; a day is a sanity cap
    cfg.video_tiles_bar_hide_secs = section_float(
        &table,
        "video",
        "tiles_bar_hide_secs",
        0.0..=86_400.0,
        3.0,
        label,
        w,
    );
    cfg.grid_video_slideshow = grid_slideshow_from_toml(&table, label, w);
    cfg.grid_cell = section_integer(
        &table,
        "grid",
        "cell",
        &GRID_CELL_RANGE,
        DEFAULT_GRID_CELL,
        label,
        w,
    );
    cfg.grid_stars = section_bool(&table, "grid", "stars", true, label, w);
    cfg.grid_rows = section_choice(
        &table,
        "grid",
        "shape",
        &["folder", "rows"],
        "folder",
        label,
        w,
    ) == "rows";
    cfg.grid_names = section_bool(&table, "grid", "names", false, label, w);
    cfg.grid_line = section_bool(&table, "grid", "line", true, label, w);
    let bursts = ["line", "folded", "off"];
    cfg.grid_bursts = match section_choice(&table, "grid", "bursts", &bursts, "line", label, w) {
        "folded" => crate::burst::Show::Folded,
        "off" => crate::burst::Show::Off,
        _ => crate::burst::Show::Line,
    };
    cfg.grid_burst_gap_s =
        section_integer(&table, "grid", "burst_gap_s", &(0..=10), 1, label, w) as u32;
    let format = table.get("grid").and_then(|g| g.as_table());
    if let Some(v) = format.and_then(|g| g.get("name_format")) {
        // a value of another kind is said by the check of the known keys
        match v.as_str().map(crate::cell_name::Format::parse) {
            Some(Ok(f)) => cfg.grid_name_format = f,
            Some(Err(why)) => w.push(format!(
                "config: {label} [grid] name_format: {why}, using \"{{name}}\""
            )),
            None => {}
        }
    }
    cfg.ipc_server_auto =
        section_choice(&table, "ipc", "server", &["off", "auto"], "off", label, w) == "auto";
    cfg.http_max_mb = section_integer(
        &table,
        "http",
        "max_mb",
        &(1..=4096),
        crate::source::HTTP_MAX_MB_DEFAULT as usize,
        label,
        w,
    );
    cfg.batch = batch_from_toml(&table, label, w);
    cfg.sheet = sheet_from_toml(&table, label, w);
    cfg.organize_rename_pattern = pattern_from_toml(
        &table,
        "rename_pattern",
        crate::organize::DEFAULT_RENAME_PATTERN,
        label,
        w,
    );
    cfg.organize_folder_pattern = pattern_from_toml(
        &table,
        "folder_pattern",
        crate::organize::DEFAULT_FOLDER_PATTERN,
        label,
        w,
    );
    let (theme, name, source) = theme_from_toml(&table, label, themes, w);
    (cfg.palette, cfg.colors_over) = colors_from_toml(&table, theme, label, w);
    cfg.theme = name;
    cfg.theme_source = source;
    cfg
}

/// An `[organize]` pattern: a non-empty string with no `..` component and, for the rename pattern,
/// no `/` (a rename stays in its folder). Anything else warns and falls back to the built-in.
fn pattern_from_toml(
    table: &toml::Table,
    key: &str,
    default: &str,
    label: &str,
    w: &mut Vec<String>,
) -> String {
    let Some(v) = table
        .get("organize")
        .and_then(|o| o.as_table())
        .and_then(|o| o.get(key))
    else {
        return default.to_string();
    };
    let ok = |s: &str| {
        !s.trim().is_empty()
            && !s.split('/').any(|c| c == "..")
            && !s.starts_with('/')
            && (key != "rename_pattern" || !s.contains('/'))
    };
    match v.as_str() {
        Some(s) if ok(s) => s.to_string(),
        _ => {
            w.push(format!(
                "config: {label} [organize] {key} must be a relative pattern (no '..', rename: no '/'), using \"{default}\""
            ));
            default.to_string()
        }
    }
}

/// The `[batch]` table: defaults of the produce commands (flags override each one).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchConfig {
    /// `shrink_size` (16-65535, default 2048): the long edge `blik shrink` fits into.
    pub shrink_size: u32,
    /// `jpeg_quality` (1-100, default 85).
    pub jpeg_quality: u8,
    /// `avif_quality` (1-100, default 70).
    pub avif_quality: u8,
    /// `webp_quality` (1-100, default 80): lossy WebP (D-072).
    pub webp_quality: u8,
    /// `avif_speed` (1 slowest / smallest - 10 fastest, default 6).
    pub avif_speed: u8,
    /// `jobs` (0-64, default 0 = min(cores, 4)): images processed at once.
    pub jobs: usize,
    /// `metadata` ("all" | "none", default "all", D-067): carry the source's metadata.
    pub metadata: bool,
    /// `export_dir` (default "" = an `export/` subfolder of each image's folder): where the GUI's
    /// alt+s / alt+x write (D-070); see `batch::export_dir`.
    pub export_dir: String,
}

impl Default for BatchConfig {
    fn default() -> Self {
        use crate::batch::*;
        BatchConfig {
            shrink_size: DEFAULT_SHRINK_SIZE,
            jpeg_quality: DEFAULT_JPEG_QUALITY,
            avif_quality: DEFAULT_AVIF_QUALITY,
            webp_quality: DEFAULT_WEBP_QUALITY,
            avif_speed: DEFAULT_AVIF_SPEED,
            jobs: 0,
            metadata: true,
            export_dir: String::new(),
        }
    }
}

fn batch_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> BatchConfig {
    let d = BatchConfig::default();
    let int =
        |key: &str, range: std::ops::RangeInclusive<i64>, default: usize, w: &mut Vec<String>| {
            section_integer(table, "batch", key, &range, default, label, w)
        };
    let metadata = match table
        .get("batch")
        .and_then(|b| b.as_table())
        .and_then(|b| b.get("metadata"))
    {
        None => d.metadata,
        Some(v) => match v.as_str() {
            Some("all") => true,
            Some("none") => false,
            _ => {
                w.push(format!(
                    "config: {label} [batch] metadata must be \"all\" or \"none\", using all"
                ));
                d.metadata
            }
        },
    };
    let export_dir = match table
        .get("batch")
        .and_then(|b| b.as_table())
        .and_then(|b| b.get("export_dir"))
    {
        None => d.export_dir.clone(),
        Some(v) => match v.as_str() {
            Some(s) => s.to_string(),
            None => {
                w.push(format!(
                    "config: {label} [batch] export_dir must be a string (a folder), using export/"
                ));
                d.export_dir.clone()
            }
        },
    };
    BatchConfig {
        shrink_size: int("shrink_size", 16..=65535, d.shrink_size as usize, w) as u32,
        jpeg_quality: int("jpeg_quality", 1..=100, d.jpeg_quality as usize, w) as u8,
        avif_quality: int("avif_quality", 1..=100, d.avif_quality as usize, w) as u8,
        webp_quality: int("webp_quality", 1..=100, d.webp_quality as usize, w) as u8,
        avif_speed: int("avif_speed", 1..=10, d.avif_speed as usize, w) as u8,
        jobs: int("jobs", 0..=64, d.jobs, w),
        metadata,
        export_dir,
    }
}

/// The `[sheet]` table: a theme preset (`crate::sheet::THEMES`) and colour overrides; the
/// `--theme` / `--background` / `--ink` flags override each one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SheetConfig {
    /// `theme` (default "dark", D-102).
    pub theme: Option<String>,
    /// `background` / `ink`: "R,G,B" or "#rrggbb"; unset = the theme's own.
    pub background: Option<[u8; 3]>,
    pub ink: Option<[u8; 3]>,
}

impl SheetConfig {
    /// The sheet's colours: `theme` (a flag) over the table's, then each colour override, a flag's
    /// over the table's.
    pub fn resolve(
        &self,
        theme: Option<&str>,
        background: Option<[u8; 3]>,
        ink: Option<[u8; 3]>,
    ) -> crate::sheet::Theme {
        let name = theme
            .or(self.theme.as_deref())
            .unwrap_or(crate::sheet::THEMES[0]);
        let mut t = crate::sheet::Theme::preset(name).unwrap_or_default();
        if let Some(rgb) = background.or(self.background) {
            t.background = rgb;
        }
        if let Some(rgb) = ink.or(self.ink) {
            t.ink = rgb;
        }
        t
    }
}

/// `[collage]` (T-065, D-133, D-141).
#[derive(Debug, Clone, PartialEq)]
pub struct CollageConfig {
    /// `count` (1-24, default 6): pictures on a page.
    pub count: usize,
    /// `layouts`: the order `v` cycles them in (default all four).
    pub layouts: Vec<crate::collage::Layout>,
    /// `slideshow = "rolling"` (one cell changes at a time) instead of `"pages"` (the default).
    pub rolling: bool,
}

impl Default for CollageConfig {
    fn default() -> Self {
        CollageConfig {
            count: 6,
            layouts: crate::collage::Layout::ALL.to_vec(),
            rolling: false,
        }
    }
}

/// The slideshow's order, transition, speed step and progress bar (`[view]`, T-065, D-138, D-141).
#[derive(Debug, Clone, PartialEq)]
pub struct SlideshowConfig {
    /// `slideshow_order = "shuffle"` (default "in-order").
    pub shuffle: bool,
    /// `slideshow_transition = "fade"` with `slideshow_fade_ms` (50-10000, default 500); `None` =
    /// "none", the default.
    pub fade_ms: Option<u32>,
    /// `slideshow_step` (0.1-60 seconds, default 0.5): what `[` / `]` add or take away.
    pub step: f32,
    /// `slideshow_progress` (default windowed), `slideshow_progress_px` (1-20, default 2),
    /// `slideshow_progress_color` ("R,G,B" or "#rrggbb"; unset = white over a dark track, D-369).
    pub progress: crate::slideshow::Progress,
    pub progress_px: f32,
    pub progress_color: Option<[u8; 3]>,
    /// `slideshow_hover_pause` (default false): the slideshow waits while the pointer is over the window.
    pub hover_pause: bool,
}

impl Default for SlideshowConfig {
    fn default() -> Self {
        SlideshowConfig {
            shuffle: false,
            fade_ms: None,
            step: 0.5,
            progress: crate::slideshow::Progress::Windowed,
            progress_px: 2.0,
            progress_color: None,
            hover_pause: false,
        }
    }
}

fn collage_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> CollageConfig {
    use crate::collage::Layout;
    let mut c = CollageConfig {
        count: section_integer(table, "collage", "count", &(1..=24), 6, label, w),
        rolling: section_choice(
            table,
            "collage",
            "slideshow",
            &["pages", "rolling"],
            "pages",
            label,
            w,
        ) == "rolling",
        ..CollageConfig::default()
    };
    let Some(v) = table
        .get("collage")
        .and_then(|t| t.as_table())
        .and_then(|t| t.get("layouts"))
    else {
        return c;
    };
    let names: Vec<&str> = Layout::ALL.iter().map(|l| l.name()).collect();
    let mut layouts = Vec::new();
    for item in v.as_array().map(Vec::as_slice).unwrap_or_default() {
        // the picture collage's four only: centre and best are the video tiles' (D-229)
        match item
            .as_str()
            .and_then(Layout::from_name)
            .filter(|l| Layout::ALL.contains(l))
        {
            Some(l) if !layouts.contains(&l) => layouts.push(l),
            Some(_) => {}
            None => w.push(format!(
                "config: {label} [collage] layouts: {item} is not one of {}",
                names.join(" | ")
            )),
        }
    }
    if layouts.is_empty() {
        w.push(format!(
            "config: {label} [collage] layouts must list at least one of {}, using all",
            names.join(" | ")
        ));
    } else {
        c.layouts = layouts;
    }
    c
}

fn slideshow_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> SlideshowConfig {
    use crate::slideshow::Progress;
    let d = SlideshowConfig::default();
    let fade = section_choice(
        table,
        "view",
        "slideshow_transition",
        &["none", "fade"],
        "none",
        label,
        w,
    ) == "fade";
    let fade_ms = section_integer(
        table,
        "view",
        "slideshow_fade_ms",
        &(50..=10000),
        500,
        label,
        w,
    );
    let progress = section_choice(
        table,
        "view",
        "slideshow_progress",
        &Progress::NAMES,
        "windowed",
        label,
        w,
    );
    let view = table.get("view").and_then(|v| v.as_table());
    let progress_color = view.and_then(|v| v.get("slideshow_progress_color")).and_then(|v| {
        let rgb = v.as_str().and_then(crate::sheet::parse_rgb);
        if rgb.is_none() {
            w.push(format!(
                "config: {label} [view] slideshow_progress_color must be a \"R,G,B\" or \"#rrggbb\" string, using white"
            ));
        }
        rgb
    });
    SlideshowConfig {
        shuffle: section_choice(
            table,
            "view",
            "slideshow_order",
            &["in-order", "shuffle"],
            "in-order",
            label,
            w,
        ) == "shuffle",
        fade_ms: fade.then_some(fade_ms as u32),
        step: section_float(
            table,
            "view",
            "slideshow_step",
            0.1..=60.0,
            d.step,
            label,
            w,
        ),
        progress: Progress::from_name(progress).unwrap_or(d.progress),
        progress_px: section_integer(
            table,
            "view",
            "slideshow_progress_px",
            &(1..=20),
            2,
            label,
            w,
        ) as f32,
        progress_color,
        hover_pause: section_bool(table, "view", "slideshow_hover_pause", false, label, w),
    }
}

/// A number `[section] key` inside `range`; a missing key yields `default`, a wrong one warns.
fn section_float(
    table: &toml::Table,
    section: &str,
    key: &str,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    label: &str,
    warnings: &mut Vec<String>,
) -> f32 {
    let Some(val) = table
        .get(section)
        .and_then(|v| v.as_table())
        .and_then(|s| s.get(key))
    else {
        return default;
    };
    let n = val
        .as_float()
        .or_else(|| val.as_integer().map(|i| i as f64))
        .map(|f| f as f32);
    match n {
        Some(f) if f.is_finite() && range.contains(&f) => f,
        _ => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be a number from {} to {}, using {default}",
                range.start(),
                range.end()
            ));
            default
        }
    }
}

fn sheet_from_toml(table: &toml::Table, label: &str, w: &mut Vec<String>) -> SheetConfig {
    let mut c = SheetConfig::default();
    let Some(sheet) = table.get("sheet").and_then(|v| v.as_table()) else {
        return c;
    };
    if let Some(v) = sheet.get("theme") {
        match v.as_str() {
            Some(name) if crate::sheet::Theme::preset(name).is_some() => {
                c.theme = Some(name.to_string())
            }
            _ => w.push(format!(
                "config: {label} [sheet] theme must be one of {}, using dark",
                crate::sheet::THEMES.join(" | ")
            )),
        }
    }
    let mut colour = |key: &str| {
        let v = sheet.get(key)?;
        let rgb = v.as_str().and_then(crate::sheet::parse_rgb);
        if rgb.is_none() {
            w.push(format!(
                "config: {label} [sheet] {key} must be a \"R,G,B\" or \"#rrggbb\" string, using the theme's"
            ));
        }
        rgb
    };
    c.background = colour("background");
    c.ink = colour("ink");
    c
}

/// Warn about tables and keys blik does not know (a typo like `[perf] thumb_wokers` must not be silent).
/// Rule 32's check of a parsed config (T-355, D-340): the errors (an unknown table or key, a value of
/// the wrong kind, a bad `[keys.NAME]` / `[targets]` / `[open_with]` entry), each with the file, the
/// line and the key, and the warnings for keys an older blik read (`retired`).
fn strict_check(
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

/// Built-in `[edit] crop_aspect_ratios`.
pub const DEFAULT_CROP_ASPECTS: [(u32, u32); 4] = [(1, 1), (4, 3), (3, 2), (16, 9)];

/// Parse `[edit] crop_aspect_ratios`: an array of "W:H" strings (both whole numbers above 0). A bad
/// entry warns and is skipped; an unset key gives the built-in four; an empty array turns the snap off.
fn crop_aspects_from_toml(
    table: &toml::Table,
    label: &str,
    w: &mut Vec<String>,
) -> Vec<(u32, u32)> {
    let Some(val) = table
        .get("edit")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("crop_aspect_ratios"))
    else {
        return DEFAULT_CROP_ASPECTS.to_vec();
    };
    let Some(arr) = val.as_array() else {
        w.push(format!(
            "config: {label} [edit] crop_aspect_ratios must be an array like [\"1:1\", \"3:2\"], using the built-in list"
        ));
        return DEFAULT_CROP_ASPECTS.to_vec();
    };
    let mut out = Vec::new();
    for v in arr {
        let parsed = v.as_str().and_then(|s| {
            let (a, b) = s.trim().split_once(':')?;
            let (a, b) = (a.trim().parse::<u32>().ok()?, b.trim().parse::<u32>().ok()?);
            (a > 0 && b > 0).then_some((a, b))
        });
        match parsed {
            Some(r) => out.push(r),
            None => w.push(format!(
                "config: {label} [edit] crop_aspect_ratios entry {v} is not \"W:H\" (like \"3:2\"), ignored"
            )),
        }
    }
    out
}

/// Parse `[cull] companion_exts` (an array of extensions; default the built-in list). Non-strings and
/// image extensions warn and are dropped: a companion must never be a playlist item, or moving one
/// image would pull another off the disk behind the list.
fn companion_rule_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> crate::fileops::CompanionRule {
    let Some(val) = table
        .get("cull")
        .and_then(|c| c.as_table())
        .and_then(|c| c.get("companion_exts"))
    else {
        return crate::fileops::CompanionRule::builtin();
    };
    let Some(arr) = val.as_array() else {
        warnings.push(format!(
            "config: {label} [cull] companion_exts must be an array of strings, using the built-in list"
        ));
        return crate::fileops::CompanionRule::builtin();
    };
    let mut exts = Vec::new();
    for v in arr {
        match v.as_str() {
            Some(e)
                if crate::scan::is_image(Path::new(&format!(
                    "x.{}",
                    e.trim_start_matches('.')
                ))) =>
            {
                warnings.push(format!(
                    "config: {label} [cull] companion_exts '{e}' is an image type, ignored"
                ))
            }
            Some(e) => exts.push(e.to_string()),
            None => warnings.push(format!(
                "config: {label} [cull] companion_exts entries must be strings, one ignored"
            )),
        }
    }
    crate::fileops::CompanionRule::new(exts)
}

/// Parse `[info] fields` (an array of field-name strings) into the overlay's field list. An unset key / bad
/// table yields [`default_info_fields`]; unknown names or non-strings warn and are skipped; an explicit empty
/// array yields an empty overlay (the user asked for nothing).
fn info_fields_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> Vec<InfoField> {
    field_list_from_toml(table, "fields", default_info_fields, label, warnings)
}

/// One `[info]` list of field names (`fields`, `video_fields`), as [`info_fields_from_toml`] says.
fn field_list_from_toml<T: FromStr<Err = String>>(
    table: &toml::Table,
    key: &str,
    default: fn() -> Vec<T>,
    label: &str,
    warnings: &mut Vec<String>,
) -> Vec<T> {
    let Some(info) = table.get("info").and_then(|v| v.as_table()) else {
        return default();
    };
    let Some(val) = info.get(key) else {
        return default();
    };
    let Some(arr) = val.as_array() else {
        warnings.push(format!(
            "config: {label} [info] {key} must be an array of strings, using defaults"
        ));
        return default();
    };
    let mut fields = Vec::new();
    for item in arr {
        match item.as_str() {
            Some(s) => match s.parse::<T>() {
                Ok(f) => fields.push(f),
                Err(e) => warnings.push(format!("config: {label} [info] {e}")),
            },
            None => warnings.push(format!(
                "config: {label} [info] {key} entries must be strings"
            )),
        }
    }
    fields
}

/// Parse `[view] slideshow_secs` (a number, seconds; default 4). Values outside [`SLIDESHOW_SECS_RANGE`],
/// non-finite, or wrong-typed warn and fall back to the default (a runaway-fast slideshow is almost certainly
/// a mistake; an infinite one would panic the timer).
fn view_slideshow_secs(table: &toml::Table, label: &str, warnings: &mut Vec<String>) -> f32 {
    let Some(view) = table.get("view").and_then(|v| v.as_table()) else {
        return DEFAULT_SLIDESHOW_SECS;
    };
    let Some(val) = view.get("slideshow_secs") else {
        return DEFAULT_SLIDESHOW_SECS;
    };
    let secs = val
        .as_float()
        .or_else(|| val.as_integer().map(|i| i as f64));
    match secs {
        Some(s) if s.is_finite() && SLIDESHOW_SECS_RANGE.contains(&s) => s as f32,
        Some(_) => {
            warnings.push(format!(
                "config: {label} [view] slideshow_secs must be between 0.1 and 86400, using {DEFAULT_SLIDESHOW_SECS}"
            ));
            DEFAULT_SLIDESHOW_SECS
        }
        None => {
            warnings.push(format!(
                "config: {label} [view] slideshow_secs must be a number, using {DEFAULT_SLIDESHOW_SECS}"
            ));
            DEFAULT_SLIDESHOW_SECS
        }
    }
}

/// `[perf] renderer` (T-048, D-110). The bench on an RX 9070 (journal 0093): `Vulkan` 121 MB of VRAM,
/// `VulkanPerformance` 285 MB, `Gl` 179 MB; GL opens about 85 ms sooner; next image and zoom the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// Vulkan (OpenGL where there is none), the graphics memory reserved in small blocks (8-64 MB).
    Vulkan,
    /// Vulkan with wgpu's own default: big blocks (128-256 MB), the 0.6.23 behaviour.
    VulkanPerformance,
    /// OpenGL only: the fastest start.
    Gl,
    /// eframe's own OpenGL renderer (glow), not wgpu: what videos play through (D-179, T-117).
    Glow,
}

impl FromStr for Renderer {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "vulkan" => Ok(Renderer::Vulkan),
            "vulkan-performance" => Ok(Renderer::VulkanPerformance),
            "gl" => Ok(Renderer::Gl),
            "glow" => Ok(Renderer::Glow),
            other => Err(format!(
                "renderer '{other}' is not one of vulkan | vulkan-performance | gl | glow"
            )),
        }
    }
}

/// Parse `[perf] renderer` (unset = None, the build's default). A wrong value warns and keeps the
/// build's default.
fn perf_renderer_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> Option<Renderer> {
    let v = table
        .get("perf")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("renderer"))?;
    match v.as_str() {
        Some(s) => s
            .parse()
            .map_err(|e: String| {
                warnings.push(format!(
                    "config: {label} [perf] {e}, using the build's default"
                ));
            })
            .ok(),
        None => {
            warnings.push(format!(
                "config: {label} [perf] renderer must be a string (vulkan | vulkan-performance | gl | \
                 glow), using the build's default"
            ));
            None
        }
    }
}

/// Parse `[edit] undo` (trash | memory | off, default trash). A wrong value warns and keeps trash.
fn edit_undo_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> crate::edit_undo::UndoMode {
    let default = crate::edit_undo::UndoMode::Trash;
    let Some(v) = table
        .get("edit")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("undo"))
    else {
        return default;
    };
    match v.as_str() {
        Some(s) => s.parse().unwrap_or_else(|e: String| {
            warnings.push(format!("config: {label} [edit] {e}, using trash"));
            default
        }),
        None => {
            warnings.push(format!(
                "config: {label} [edit] undo must be a string (trash | memory | off), using trash"
            ));
            default
        }
    }
}

/// `[info] shows` (T-506, D-425): what `i` shows on a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InfoShows {
    /// The full panel, then off (the default).
    Full,
    /// The short one, then off.
    Short,
    /// Short, full, off: T-106's way.
    Both,
}

/// `[video] single_ui` (T-495, D-415, D-419): whose controls a video alone in the view has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SingleUi {
    /// mpv's: its osc, or the scripts of the mpv folder and profile (uosc).
    Uosc,
    /// blik's strip, the default since 0.6.148; the core runs no osc and no scripts.
    Blik,
}

/// `[video] at_end` (T-124, D-184): what a video's end does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoEnd {
    /// Go on to the next file by itself (the default); after the list's last file blik quits, as mpv
    /// does, unless a controller started it (D-244).
    Next,
    /// Hold the last frame; Right moves on (0.6.43's way).
    Stay,
}

impl FromStr for VideoEnd {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "next" => Ok(VideoEnd::Next),
            "stay" => Ok(VideoEnd::Stay),
            other => Err(format!("at_end '{other}' is not one of next | stay")),
        }
    }
}

/// Parse `[video] at_end` (next | stay, default next). A wrong value warns and keeps next.
fn video_at_end_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> VideoEnd {
    let Some(v) = table
        .get("video")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("at_end"))
    else {
        return VideoEnd::Next;
    };
    match v.as_str() {
        Some(s) => s.parse().unwrap_or_else(|e: String| {
            warnings.push(format!("config: {label} [video] {e}, using next"));
            VideoEnd::Next
        }),
        None => {
            warnings.push(format!(
                "config: {label} [video] at_end must be a string (next | stay), using next"
            ));
            VideoEnd::Next
        }
    }
}

/// `[video] tile_sound` (D-210, D-226): which video tiles play their sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileSound {
    /// Only the tile with the keyboard focus (the default).
    Focused,
    /// Every tile, mixed (the controller's setting).
    All,
}

impl TileSound {
    /// The names `[video] tile_sound` and `--tile-sound` (T-176, D-230) take.
    pub const NAMES: [&'static str; 2] = ["focused", "all"];

    /// The setting a name stands for; None for any other word.
    pub fn from_name(name: &str) -> Option<TileSound> {
        match name {
            "focused" => Some(TileSound::Focused),
            "all" => Some(TileSound::All),
            _ => None,
        }
    }
}

/// `[video] tile_focus` (T-271, D-313): what focuses a tile besides the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileFocus {
    /// The pointer moving into a tile focuses it (the default); a click does too.
    Pointer,
    /// Only a click focuses a tile (before 0.6.96).
    Click,
}

impl TileFocus {
    /// The names `[video] tile_focus` takes.
    pub const NAMES: [&'static str; 2] = ["pointer", "click"];

    /// The setting a name stands for; None for any other word.
    pub fn from_name(name: &str) -> Option<TileFocus> {
        match name {
            "pointer" => Some(TileFocus::Pointer),
            "click" => Some(TileFocus::Click),
            _ => None,
        }
    }
}

/// `[view] wide_colour` (T-460, D-436): when a photo's colours past sRGB go to the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WideColour {
    /// While the screen is in HDR, which the compositor tells (the default).
    Auto,
    /// Always: a wide screen that is not in HDR, which it does not tell.
    On,
    Off,
}

/// `[view] list_end` (T-458, D-413): where a second next leads at the end of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListEnd {
    /// The next folder beside this one that holds files (the default).
    Folder,
    /// The list's other end.
    First,
    Stop,
}

/// `[view] loupe` (T-461, D-414): the forms its key steps through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Loupe {
    /// Off, the panel, the lens, off (the default).
    Both,
    Panel,
    Lens,
}

/// The loupe as shown: a panel at the top left, or a lens beside the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoupeForm {
    Panel,
    Lens,
}

/// `[video] tiles_bar` (T-364, D-358): where the tiles window's bar sits, a strip of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilesBar {
    /// Along the bottom edge (the default).
    Bottom,
    Top,
    Left,
    Right,
    /// No bar: the tiles fill the window, as before 0.6.124.
    Off,
}

impl TilesBar {
    /// The names `[video] tiles_bar` takes.
    pub const NAMES: [&'static str; 5] = ["bottom", "top", "left", "right", "off"];

    /// The setting a name stands for; None for any other word.
    pub fn from_name(name: &str) -> Option<TilesBar> {
        match name {
            "bottom" => Some(TilesBar::Bottom),
            "top" => Some(TilesBar::Top),
            "left" => Some(TilesBar::Left),
            "right" => Some(TilesBar::Right),
            "off" => Some(TilesBar::Off),
            _ => None,
        }
    }
}

/// `[grid] video_slideshow` (T-139, D-224): which grid cell of a video flips through its keyframes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSlideshow {
    /// The cell under the keyboard cursor (the default).
    Selected,
    /// The cell under the mouse pointer.
    Hover,
    /// Both of those (two at most).
    Both,
    /// No cell: every video keeps its one grid frame.
    Off,
}

impl GridSlideshow {
    /// Whether the cursor's cell flips.
    pub fn selected(self) -> bool {
        matches!(self, GridSlideshow::Selected | GridSlideshow::Both)
    }
    /// Whether the pointer's cell flips.
    pub fn hover(self) -> bool {
        matches!(self, GridSlideshow::Hover | GridSlideshow::Both)
    }
}

impl FromStr for GridSlideshow {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s.trim().to_ascii_lowercase().as_str() {
            "selected" => Ok(GridSlideshow::Selected),
            "hover" => Ok(GridSlideshow::Hover),
            "both" => Ok(GridSlideshow::Both),
            "off" => Ok(GridSlideshow::Off),
            other => Err(format!(
                "video_slideshow '{other}' is not one of selected | hover | both | off"
            )),
        }
    }
}

/// Parse `[grid] video_slideshow` (default selected). A wrong value warns and keeps selected.
fn grid_slideshow_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> GridSlideshow {
    let Some(v) = table
        .get("grid")
        .and_then(|e| e.as_table())
        .and_then(|e| e.get("video_slideshow"))
    else {
        return GridSlideshow::Selected;
    };
    match v.as_str() {
        Some(s) => s.parse().unwrap_or_else(|e: String| {
            warnings.push(format!("config: {label} [grid] {e}, using selected"));
            GridSlideshow::Selected
        }),
        None => {
            warnings.push(format!(
                "config: {label} [grid] video_slideshow must be a string (selected | hover | both | \
                 off), using selected"
            ));
            GridSlideshow::Selected
        }
    }
}

/// Parse `[view] sort` (name | mtime | size, default name) and `[view] sort_reverse` (bool, default false).
/// Unknown / wrong-typed values warn and fall back to the default.
fn view_sort_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> (SortKey, bool) {
    let Some(view) = table.get("view").and_then(|v| v.as_table()) else {
        return (SortKey::Natural, false);
    };
    let sort = match view.get("sort") {
        None => SortKey::Natural,
        Some(v) => match v.as_str() {
            Some(s) => s.parse().unwrap_or_else(|e: String| {
                warnings.push(format!("config: {label} [view] {e}"));
                SortKey::Natural
            }),
            None => {
                warnings.push(format!(
                    "config: {label} [view] sort must be a string (natural | name | mtime | size)"
                ));
                SortKey::Natural
            }
        },
    };
    let reverse = match view.get("sort_reverse") {
        None => false,
        Some(v) => v.as_bool().unwrap_or_else(|| {
            warnings.push(format!(
                "config: {label} [view] sort_reverse must be true or false"
            ));
            false
        }),
    };
    (sort, reverse)
}

/// Parse a command line given as an array of strings (`["wl-copy", "--type", "{mime}"]`): run
/// directly, never through a shell. Missing = `default`; empty, or anything but strings, warns and
/// yields `default`.
fn argv_from_toml(
    table: &toml::Table,
    section: &str,
    key: &str,
    default: &[&str],
    label: &str,
    warnings: &mut Vec<String>,
) -> Vec<String> {
    let fallback = || default.iter().map(|s| s.to_string()).collect();
    let Some(v) = table
        .get(section)
        .and_then(|s| s.as_table())
        .and_then(|s| s.get(key))
    else {
        return fallback();
    };
    let parsed: Option<Vec<String>> = v
        .as_array()
        .and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect());
    match parsed {
        Some(argv) if !argv.is_empty() && !argv[0].is_empty() => argv,
        _ => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be a non-empty array of strings like [\"{}\"] - using the built-in",
                default.join("\", \"")
            ));
            fallback()
        }
    }
}

/// Parse a `[section] key` that must be one of `choices`; missing = `default`, anything else warns
/// and yields `default`.
fn section_choice(
    table: &toml::Table,
    section: &str,
    key: &str,
    choices: &[&'static str],
    default: &'static str,
    label: &str,
    warnings: &mut Vec<String>,
) -> &'static str {
    let Some(v) = table
        .get(section)
        .and_then(|s| s.as_table())
        .and_then(|s| s.get(key))
    else {
        return default;
    };
    match v.as_str().and_then(|s| choices.iter().find(|c| **c == s)) {
        Some(c) => c,
        None => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be one of {} - using \"{default}\"",
                choices.join(" | ")
            ));
            default
        }
    }
}

/// Parse a boolean `[section] key` (`[cull] arm_on_start`, `[view] slideshow_loop`, `[mouse]
/// click_navigates`). A missing section / key yields `default`; a non-boolean value warns and yields
/// `default`.
fn section_bool(
    table: &toml::Table,
    section: &str,
    key: &str,
    default: bool,
    label: &str,
    warnings: &mut Vec<String>,
) -> bool {
    let Some(sect) = table.get(section).and_then(|v| v.as_table()) else {
        return default;
    };
    let Some(val) = sect.get(key) else {
        return default;
    };
    match val.as_bool() {
        Some(b) => b,
        None => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be true or false, using {default}"
            ));
            default
        }
    }
}

/// Parse `[perf] thumb_workers` (an integer in [`THUMB_WORKERS_RANGE`]) into a pool width. An unset key
/// yields [`DEFAULT_THUMB_WORKERS`]; an out-of-range or non-integer value warns and defaults.
fn perf_thumb_workers(table: &toml::Table, label: &str, warnings: &mut Vec<String>) -> usize {
    perf_integer(
        table,
        "thumb_workers",
        &THUMB_WORKERS_RANGE,
        DEFAULT_THUMB_WORKERS,
        label,
        warnings,
    )
}

/// Parse one integer key of `[perf]` within `range`. An unset key yields `default`; an out-of-range or
/// non-integer value warns and yields `default`.
fn perf_integer(
    table: &toml::Table,
    key: &str,
    range: &std::ops::RangeInclusive<i64>,
    default: usize,
    label: &str,
    warnings: &mut Vec<String>,
) -> usize {
    section_integer(table, "perf", key, range, default, label, warnings)
}

/// Parse one integer key of `[section]` within `range`. An unset section / key yields `default`; an
/// out-of-range or non-integer value warns and yields `default`.
fn section_integer(
    table: &toml::Table,
    section: &str,
    key: &str,
    range: &std::ops::RangeInclusive<i64>,
    default: usize,
    label: &str,
    warnings: &mut Vec<String>,
) -> usize {
    let Some(sect) = table.get(section).and_then(|v| v.as_table()) else {
        return default;
    };
    let Some(val) = sect.get(key) else {
        return default;
    };
    match val.as_integer() {
        Some(n) if range.contains(&n) => n as usize,
        Some(n) => {
            warnings.push(format!(
                "config: {label} [{section}] {key} {n} is out of {}..{}, using {default}",
                range.start(),
                range.end()
            ));
            default
        }
        None => {
            warnings.push(format!(
                "config: {label} [{section}] {key} must be an integer, using {default}"
            ));
            default
        }
    }
}

/// Parse the `[targets]` table (slots "1".."9" -> directory path; leading `~` expands to $HOME) into a
/// 9-slot array. Invalid slot names / non-string values warn and are skipped.
fn targets_from_toml(
    table: &toml::Table,
    label: &str,
    warnings: &mut Vec<String>,
) -> [Option<PathBuf>; 9] {
    let mut targets = no_targets();
    let Some(tt) = table.get("targets").and_then(|v| v.as_table()) else {
        return targets;
    };
    for (slot, val) in tt {
        let n = match slot.parse::<u8>() {
            Ok(n) if (1..=9).contains(&n) => n as usize,
            _ => {
                warnings.push(format!(
                    "config: {label} [targets] slot '{slot}' is not 1..9, ignored"
                ));
                continue;
            }
        };
        match val.as_str() {
            Some(s) => targets[n - 1] = Some(expand_tilde(s)),
            None => warnings.push(format!(
                "config: {label} [targets] slot '{slot}' must be a string path"
            )),
        }
    }
    targets
}

/// Expand a leading `~/` or a bare `~` to `$HOME`; otherwise the path verbatim.
fn expand_tilde(s: &str) -> PathBuf {
    if let Some(rest) = s.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    } else if s == "~" {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(s)
}

/// Overlay the `[keys.<mode>]` tables onto `keymap`. Entries apply in FILE order (the `toml` crate's
/// `preserve_order`), so when two spellings name the same key the later line wins - and warns. `label`
/// names the source in warnings. Returns non-fatal warnings.
fn apply_keys(keymap: &mut Keymap, table: &toml::Table, label: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    if let Some(keys) = table.get("keys").and_then(|v| v.as_table()) {
        for (mode_name, mode_val) in keys {
            let mode = match mode_name.as_str() {
                "viewer" => Mode::Viewer,
                "grid" => Mode::Grid,
                "tree" => Mode::Tree,
                "compare" => Mode::Compare,
                "collage" => Mode::Collage,
                "video" => Mode::Video,
                "tiles" => Mode::Tiles,
                other => {
                    warnings.push(format!(
                        "config: {label} unknown mode '[keys.{other}]' ignored"
                    ));
                    continue;
                }
            };
            let Some(tbl) = mode_val.as_table() else {
                warnings.push(format!(
                    "config: {label} [keys.{mode_name}] must be a table"
                ));
                continue;
            };
            let mut entries = Vec::new();
            for (k, v) in tbl {
                match v.as_str() {
                    Some(cmd) => entries.push((k.clone(), cmd.to_string())),
                    None => warnings.push(format!(
                        "config: {label} [keys.{mode_name}] '{k}' must map to a string command"
                    )),
                }
            }
            warnings.extend(
                keymap
                    .apply_table(mode, &entries)
                    .into_iter()
                    .map(|w| format!("config: {label} {w}")),
            );
        }
    }
    warnings
}

// --- init --------------------------------------------------------------------------------------------

/// What `init` did.
pub enum InitResult {
    /// Wrote a fresh config file.
    Written(PathBuf),
    /// A config file already exists - left untouched.
    Exists(PathBuf),
    /// Could not determine or write the path.
    Failed(String),
}

/// The template's commented `[perf]` head that the first config write turns into this machine's own
/// decode ceiling (T-141, D-203).
const TEMPLATE_PERF: &str =
    "# [perf]\n# thumb_workers = 6\n# cache_mb = 256\n# decode_max_mb = 2048\n";

/// The machine's RAM in MiB from `/proc/meminfo`'s `MemTotal` line (kB); None when it is missing or
/// not a number in kB.
fn mem_total_mib(meminfo: &str) -> Option<u64> {
    let rest = meminfo.lines().find_map(|l| l.strip_prefix("MemTotal:"))?;
    let mut parts = rest.split_whitespace();
    let kb: u64 = parts.next()?.parse().ok()?;
    (parts.next() == Some("kB")).then_some(kb / 1024)
}

/// The RAM in whole GiB, rounded up: the kernel reports a little less than the installed size (an
/// 8 GB machine about 7.6 GiB).
fn ram_gib(ram_mib: u64) -> u64 {
    ram_mib.div_ceil(1024)
}

/// `[perf] decode_max_mb` for a machine with `ram_mib` of RAM (T-141): a quarter of it, the RAM
/// counted in whole GiB (8 GB -> 2048, 32 GB -> 8192), within the key's range. Unknown RAM keeps the
/// default.
pub fn decode_max_for_ram(ram_mib: Option<u64>) -> usize {
    let Some(ram) = ram_mib else {
        return DEFAULT_DECODE_MAX_MB;
    };
    let (lo, hi) = (
        *DECODE_MAX_MB_RANGE.start() as u64,
        *DECODE_MAX_MB_RANGE.end() as u64,
    );
    (ram_gib(ram) * 256).clamp(lo, hi) as usize
}

/// The template a first config write puts down on this machine: `[perf] decode_max_mb` set from its
/// RAM, with a comment saying so; unknown RAM leaves the template as shipped (the 2048 default).
fn machine_config(template: &str, ram_mib: Option<u64>) -> String {
    let Some(ram) = ram_mib else {
        return template.to_string();
    };
    template.replacen(
        TEMPLATE_PERF,
        &format!(
            "[perf]\n# thumb_workers = 6\n# cache_mb = 256\ndecode_max_mb = {}  # a quarter of this \
             machine's RAM ({} GiB), set at the first start\n",
            decode_max_for_ram(Some(ram)),
            ram_gib(ram)
        ),
        1,
    )
}

/// This machine's RAM in MiB (`/proc/meminfo`, read-only, D-203); None when it cannot be read.
fn machine_ram_mib() -> Option<u64> {
    std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|t| mem_total_mib(&t))
}

/// Write `text` (the complete config) to `file` if it does not already exist. Never overwrites (the
/// upgrade notice handles later template changes). Creates the parent dir.
fn init_at(file: &Path, text: &str) -> InitResult {
    if file.exists() {
        return InitResult::Exists(file.to_path_buf());
    }
    if let Some(parent) = file.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return InitResult::Failed(format!("{}: {e}", parent.display()));
        }
    }
    match std::fs::write(file, text) {
        Ok(()) => InitResult::Written(file.to_path_buf()),
        Err(e) => InitResult::Failed(format!("{}: {e}", file.display())),
    }
}

/// Seed the user's config with the complete defaults, if absent (`decode_max_mb` sized to this machine,
/// T-141). Explicit, opt-in - never called on a normal run or by the package. On a fresh write it also
/// advances the upgrade marker to the current template, so the very next run does not spuriously write
/// a `config.toml.new` identical to what was just written.
pub fn init() -> InitResult {
    let Some(file) = config_file() else {
        return InitResult::Failed("no config dir (is HOME set?)".into());
    };
    let result = init_at(&file, &machine_config(DEFAULT_CONFIG, machine_ram_mib()));
    if matches!(result, InitResult::Written(_)) {
        if let Some(marker) = state_dir().map(|d| d.join("config-template-id")) {
            write_marker(&marker, &template_id());
        }
    }
    result
}

/// The first-run answer (T-062, D-126): the complete template with `[ui] chrome` set and
/// `decode_max_mb` sized to this machine (T-141), written only when no config file exists
/// (create_new, never replacing one), and the upgrade marker advanced as [`init`] does. The GUI calls
/// it once, from the first-run question.
pub fn write_first_run(answer: crate::chrome::Chrome) -> Result<PathBuf, String> {
    let file = config_file().ok_or("no config dir (is HOME set?)")?;
    let marker = state_dir().map(|d| d.join("config-template-id"));
    write_first_run_at(&file, marker.as_deref(), answer, machine_ram_mib())
}

fn write_first_run_at(
    file: &Path,
    marker: Option<&Path>,
    answer: crate::chrome::Chrome,
    ram_mib: Option<u64>,
) -> Result<PathBuf, String> {
    use std::io::Write;
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .map_err(|e| format!("{}: {e}", file.display()))?;
    let template = machine_config(DEFAULT_CONFIG, ram_mib);
    f.write_all(crate::chrome::first_run_config(&template, answer).as_bytes())
        .map_err(|e| format!("{}: {e}", file.display()))?;
    if let Some(m) = marker {
        write_marker(m, &template_id());
    }
    Ok(file.to_path_buf())
}

// --- upgrade notice ----------------------------------------------------------------------------------

/// Write the template marker (the id of the default config a config.toml was written from). A marker
/// that cannot be written is printed, not fatal: the next start then offers config.toml.new again.
fn write_marker(marker: &Path, id: &str) {
    let written = match marker.parent() {
        Some(parent) => std::fs::create_dir_all(parent),
        None => Ok(()),
    }
    .and_then(|()| std::fs::write(marker, id));
    if let Err(e) = written {
        eprintln!(
            "blik: cannot write {}: {e} (the config update notice may repeat)",
            marker.display()
        );
    }
}

/// Stable short id of the shipped default template (FNV-1a 64, hex). Change-detection only, not crypto.
pub fn template_id() -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in DEFAULT_CONFIG.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// Core of [`maybe_write_template_update`], with paths + template injected for testing.
fn write_update_at(
    marker: &Path,
    config: &Path,
    template: &str,
    current_id: &str,
) -> Option<PathBuf> {
    let stored = std::fs::read_to_string(marker)
        .ok()
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if stored == current_id {
        return None;
    }
    // Advance the marker BEFORE writing .new, so deleting .new does not respawn it - only the NEXT template
    // change does. Runs even on a fresh install (no config yet), so a later change is measured from now.
    write_marker(marker, current_id);
    if !config.exists() {
        return None;
    }
    let new = config.with_file_name("config.toml.new");
    match std::fs::write(&new, template) {
        Ok(()) => Some(new),
        Err(e) => {
            eprintln!("blik: cannot write {}: {e}", new.display());
            None
        }
    }
}

/// Pacnew-style upgrade notice: if the shipped defaults changed since last run AND a user config exists,
/// write `config.toml.new` beside it. A failure is printed, never fatal (T-112); the user's file is never
/// touched. Call once at startup. Returns the `.new` path if one was written.
pub fn maybe_write_template_update() -> Option<PathBuf> {
    let marker = state_dir()?.join("config-template-id");
    let config = config_file()?;
    write_update_at(&marker, &config, DEFAULT_CONFIG, &template_id())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_precedence() {
        // own override wins and names the dir directly (no /blik appended).
        assert_eq!(
            resolve_from(
                Some(OsStr::new("/own")),
                Some(OsStr::new("/xdg")),
                Some(OsStr::new("/home")),
                ".config/blik"
            ),
            Some(PathBuf::from("/own"))
        );
        // empty own falls through to xdg, which names the parent (+/blik).
        assert_eq!(
            resolve_from(
                Some(OsStr::new("")),
                Some(OsStr::new("/xdg")),
                Some(OsStr::new("/home")),
                ".config/blik"
            ),
            Some(PathBuf::from("/xdg/blik"))
        );
        // no own/xdg -> HOME + tail.
        assert_eq!(
            resolve_from(None, None, Some(OsStr::new("/root")), ".config/blik"),
            Some(PathBuf::from("/root/.config/blik"))
        );
    }

    /// A TOML literal as the table the section helpers read (the app parses once in [`parse`]).
    fn table(text: &str) -> toml::Table {
        toml::from_str(text).expect("test toml")
    }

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
    fn template_reproduces_defaults() {
        // The shipped template with every setting on, applied to an empty keymap, must equal the
        // built-in defaults (no drift).
        let mut km = Keymap::default();
        let warnings = apply_keys(&mut km, &table(&all_on(DEFAULT_CONFIG)), "DEFAULT_CONFIG");
        assert!(
            warnings.is_empty(),
            "template has bad entries: {warnings:?}"
        );
        assert_eq!(km, Keymap::defaults());
    }

    #[test]
    fn template_parses_clean_to_the_builtin_defaults() {
        // The whole shipped template through the real parser: no warnings (no unknown keys, no typos), and
        // every setting equals the built-in default - the template's commented examples MATCH the code.
        let cfg = parse(DEFAULT_CONFIG, "DEFAULT_CONFIG");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.keymap, Keymap::defaults());
        assert!(cfg.targets.iter().all(|s| s.is_none()));
        assert_eq!(cfg.thumb_workers, DEFAULT_THUMB_WORKERS);
        assert!(!cfg.cull_arm_on_start);
        assert_eq!(
            cfg.cull_companions,
            crate::fileops::CompanionRule::builtin()
        );
        assert_eq!(cfg.cull_group_gap_s, DEFAULT_GROUP_GAP_S);
        assert!(cfg.files_watch);
        assert!(!parse("[files]\nwatch = false\n", "t").files_watch);
        // T-399 (D-380): on in a 0.x build, off from 1.0; either way a setting wins
        assert_eq!(cfg.log_events, env!("CARGO_PKG_VERSION_MAJOR") == "0");
        assert!(!parse("[log]\nevents = false\n", "t").log_events);
        assert!(parse("[log]\nevents = true\n", "t").log_events);
        // T-328: 0 .. a day; past that it warns and keeps 3
        assert_eq!(
            parse("[cull]\ngroup_gap_s = 10\n", "t").cull_group_gap_s,
            10
        );
        let long = parse("[cull]\ngroup_gap_s = 86401\n", "t");
        assert_eq!(long.cull_group_gap_s, DEFAULT_GROUP_GAP_S);
        assert_eq!(long.warnings.len(), 1, "{:?}", long.warnings);
        assert_eq!((cfg.sort, cfg.sort_reverse), (SortKey::Natural, false));
        assert!(!cfg.view_recursive);
        assert!(parse("[view]\nrecursive = true\n", "t").view_recursive);
        // D-146: Open folder walks subfolders unless the config says no; the command line's key
        // stays apart.
        assert!(cfg.open_folder_recursive);
        assert_eq!(cfg.video_at_end, VideoEnd::Next);
        assert!(cfg.video_hint_once);
        assert_eq!(cfg.video_tiles, crate::tiles::DEFAULT_TILES);
        assert_eq!(cfg.video_tiles_layout, crate::collage::Layout::Grid);
        assert_eq!(cfg.video_tile_sound, TileSound::Focused);
        let off = parse("[view]\nopen_folder_recursive = false\n", "t");
        assert!(!off.open_folder_recursive && !off.view_recursive);
        // D-148: the Open folder guard, 0 = off; a negative limit warns and keeps the default.
        assert_eq!(cfg.open_folder_limit, DEFAULT_OPEN_FOLDER_LIMIT);
        assert_eq!(
            parse("[advanced]\nopen_folder_limit = 0\n", "t").open_folder_limit,
            0
        );
        assert!(cfg.jpeg_scaled_first_paint);
        assert!(
            !parse("[advanced]\njpeg_scaled_first_paint = false\n", "t").jpeg_scaled_first_paint
        );
        let neg = parse("[advanced]\nopen_folder_limit = -1\n", "t");
        assert_eq!(neg.open_folder_limit, DEFAULT_OPEN_FOLDER_LIMIT);
        assert!(
            neg.warnings.iter().any(|w| w.contains("open_folder_limit")),
            "{:?}",
            neg.warnings
        );
        assert!((cfg.slideshow_secs - DEFAULT_SLIDESHOW_SECS).abs() < 1e-6);
        assert!(cfg.slideshow_loop);
        assert_eq!(cfg.info_fields, default_info_fields());
        assert!(cfg.mouse_click_navigates);
        assert!(cfg.tree_counts && !cfg.tree_show_hidden && !cfg.tree_open_on_start);
        assert_eq!(cfg.tree_width, DEFAULT_TREE_WIDTH);
        assert_eq!(cfg.tree_recent, DEFAULT_TREE_RECENT);
        assert!(cfg.edit_rotate_keeps_mtime && cfg.edit_jpeg_lossy_fallback);
        assert_eq!(
            cfg.edit_jpeg_fallback_quality,
            crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY
        );
        assert_eq!(cfg.palette, Palette::default());
    }

    #[test]
    fn companion_exts_parse_drop_images_and_off_wins() {
        use crate::fileops::CompanionRule;
        let cfg = parse(
            "[cull]\ncompanion_exts = [\"json\", \".XMP\", \"png\", 3]\n",
            "t",
        );
        assert_eq!(
            cfg.cull_companions,
            CompanionRule::new(["json".to_string(), "xmp".to_string()])
        );
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
        assert!(
            cfg.warnings[0].contains("'png' is an image type"),
            "{:?}",
            cfg.warnings
        );
        let cfg = parse(
            "[cull]\ncompanions = false\ncompanion_exts = [\"json\"]\n",
            "t",
        );
        assert!(cfg.cull_companions.is_off());
    }

    #[test]
    fn clipboard_commands_parse_and_fall_back() {
        let cfg = parse("", "t");
        assert_eq!(cfg.clipboard_image, ["wl-copy", "--type", "{mime}"]);
        assert_eq!(cfg.clipboard_text, ["wl-copy"]);
        let cfg = parse(
            "[clipboard]\nimage_command = [\"xclip\", \"-selection\", \"clipboard\", \"-t\", \"{mime}\"]\ntext_command = []\n",
            "t",
        );
        assert_eq!(cfg.clipboard_image[0], "xclip");
        assert_eq!(cfg.clipboard_text, ["wl-copy"]);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn i_shows_the_full_panel_unless_told() {
        let shows = |t: &str| parse(t, "t").info_shows;
        assert_eq!(shows(""), InfoShows::Full);
        assert_eq!(shows("[info]\nshows = \"short\"\n"), InfoShows::Short);
        assert_eq!(shows("[info]\nshows = \"both\"\n"), InfoShows::Both);
    }

    #[test]
    fn the_strip_has_a_height_and_a_single_video_blik_s_controls() {
        let cfg = parse("", "t");
        assert_eq!(
            (cfg.view_strip_height, cfg.video_single_ui),
            (32, SingleUi::Blik)
        );
        assert!(!cfg.video_single_ui_named);
        let cfg = parse(
            "[view]\nstrip_height = 64\n[video]\nsingle_ui = \"uosc\"\n",
            "t",
        );
        assert_eq!(
            (cfg.view_strip_height, cfg.video_single_ui),
            (64, SingleUi::Uosc)
        );
        assert!(cfg.video_single_ui_named && cfg.warnings.is_empty());
        let cfg = parse("[view]\nstrip_height = 20\n", "t");
        assert_eq!((cfg.view_strip_height, cfg.warnings.len()), (32, 1));
    }

    #[test]
    fn fullscreen_fit_parses_the_five_modes() {
        use crate::view::ScaleMode;
        assert_eq!(parse("", "t").view_fullscreen_fit, ScaleMode::Fit);
        assert!(parse("", "t").view_strip_detect);
        let cfg = parse("[view]\nstrip_detect = false\n", "t");
        assert!(!cfg.view_strip_detect && cfg.warnings.is_empty());
        let cfg = parse("[view]\nfullscreen_fit = \"actual\"\n", "t");
        assert_eq!(cfg.view_fullscreen_fit, ScaleMode::Actual);
        let cfg = parse("[view]\nfullscreen_fit = \"huge\"\n", "t");
        assert_eq!(
            (cfg.view_fullscreen_fit, cfg.warnings.len()),
            (ScaleMode::Fit, 1)
        );
    }

    #[test]
    fn view_transparency_is_checker_unless_background() {
        assert!(parse("", "t").view_checker);
        let cfg = parse("[view]\ntransparency = \"background\"\n", "t");
        assert!(!cfg.view_checker && cfg.warnings.is_empty());
        let cfg = parse("[view]\ntransparency = \"plaid\"\n", "t");
        assert!(cfg.view_checker);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn crop_aspect_ratios_parse_skip_bad_and_allow_empty() {
        let cfg = parse("", "t");
        assert_eq!(cfg.edit_crop_aspects, DEFAULT_CROP_ASPECTS.to_vec());
        let cfg = parse(
            "[edit]\ncrop_aspect_ratios = [\"5:4\", \" 2 : 1 \", \"0:3\", \"wide\", 7]\n",
            "t",
        );
        assert_eq!(cfg.edit_crop_aspects, vec![(5, 4), (2, 1)]);
        assert!(cfg.edit_crop_thirds);
        assert!(!parse("[edit]\ncrop_thirds = false\n", "t").edit_crop_thirds);
        assert_eq!(cfg.warnings.len(), 3, "{:?}", cfg.warnings);
        let cfg = parse("[edit]\ncrop_aspect_ratios = []\n", "t");
        assert!(cfg.edit_crop_aspects.is_empty());
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[edit]\ncrop_aspect_ratios = \"3:2\"\n", "t");
        assert_eq!(cfg.edit_crop_aspects, DEFAULT_CROP_ASPECTS.to_vec());
        assert_eq!(cfg.warnings.len(), 1);
    }

    #[test]
    fn organize_patterns_parse_and_refuse_escapes() {
        let cfg = parse("", "t");
        assert_eq!(cfg.organize_rename_pattern, "%Y%m%d_%H%M%S_{name}");
        assert_eq!(cfg.organize_folder_pattern, "%Y/%Y-%m-%d");
        let cfg = parse(
            "[organize]\nrename_pattern = \"%Y-%m-%d {name}\"\nfolder_pattern = \"%Y/%m\"\n",
            "t",
        );
        assert_eq!(cfg.organize_rename_pattern, "%Y-%m-%d {name}");
        assert_eq!(cfg.organize_folder_pattern, "%Y/%m");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse(
            "[organize]\nrename_pattern = \"%Y/{name}\"\nfolder_pattern = \"../%Y\"\n",
            "t",
        );
        assert_eq!(cfg.organize_rename_pattern, "%Y%m%d_%H%M%S_{name}");
        assert_eq!(cfg.organize_folder_pattern, "%Y/%Y-%m-%d");
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
    }

    #[test]
    fn batch_table_parses_and_warns() {
        let cfg = parse("", "t");
        assert_eq!(cfg.batch, BatchConfig::default());
        assert_eq!(cfg.batch.shrink_size, 2048);
        assert_eq!(cfg.batch.jpeg_quality, 85);
        assert_eq!(cfg.batch.webp_quality, 80);
        let cfg = parse(
            "[batch]\nshrink_size = 1920\njpeg_quality = 90\nmetadata = \"none\"\njobs = 2\nexport_dir = \"web\"\nwebp_quality = 70\n",
            "t",
        );
        assert_eq!(cfg.batch.shrink_size, 1920);
        assert_eq!(cfg.batch.jpeg_quality, 90);
        assert!(!cfg.batch.metadata);
        assert_eq!(cfg.batch.jobs, 2);
        assert_eq!(cfg.batch.export_dir, "web");
        assert_eq!(cfg.batch.webp_quality, 70);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse(
            "[batch]\navif_speed = 11\nmetadata = \"gps\"\nquality = 3\n",
            "t",
        );
        assert_eq!(cfg.batch.avif_speed, 6);
        assert!(cfg.batch.metadata);
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:4: [batch] quality is not a blik setting"]
        );
    }

    #[test]
    fn undo_depth_parses_and_warns() {
        assert_eq!(parse("", "t").undo_depth, 100);
        let cfg = parse("[undo]\ndepth = 7\n", "t");
        assert_eq!(cfg.undo_depth, 7);
        let cfg = parse("[undo]\ndepth = 0\n", "t");
        assert_eq!(cfg.undo_depth, 100);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn collage_and_slideshow_settings_parse_and_warn() {
        use crate::collage::Layout;
        use crate::slideshow::Progress;
        let cfg = parse("", "t");
        assert_eq!(cfg.collage, CollageConfig::default());
        assert_eq!(cfg.slideshow, SlideshowConfig::default());
        let cfg = parse(
            "[collage]\ncount = 9\nlayouts = [\"masonry\", \"grid\"]\nslideshow = \"rolling\"\n\
             [view]\nslideshow_order = \"shuffle\"\nslideshow_transition = \"fade\"\n\
             slideshow_fade_ms = 1000\nslideshow_step = 1\nslideshow_progress = \"always\"\n\
             slideshow_progress_px = 4\nslideshow_progress_color = \"255,0,0\"\n\
             slideshow_hover_pause = true\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.collage.count, 9);
        assert_eq!(cfg.collage.layouts, vec![Layout::Masonry, Layout::Grid]);
        assert!(cfg.collage.rolling);
        let s = &cfg.slideshow;
        assert!(s.shuffle && s.hover_pause);
        assert_eq!(s.fade_ms, Some(1000));
        assert_eq!(s.step, 1.0);
        assert_eq!(s.progress, Progress::Always);
        assert_eq!(s.progress_px, 4.0);
        assert_eq!(s.progress_color, Some([255, 0, 0]));
        // fade_ms alone does not turn the fade on
        assert_eq!(
            parse("[view]\nslideshow_fade_ms = 900\n", "t")
                .slideshow
                .fade_ms,
            None
        );
        let cfg = parse(
            "[collage]\ncount = 0\nlayouts = [\"mosaic\"]\n[view]\nslideshow_progress = \"often\"\n\
             slideshow_step = 0\nslideshow_progress_color = \"red\"\n",
            "t",
        );
        assert_eq!(cfg.collage, CollageConfig::default());
        assert_eq!(cfg.slideshow, SlideshowConfig::default());
        assert_eq!(cfg.warnings.len(), 6, "{:?}", cfg.warnings);
    }

    #[test]
    fn ui_chrome_parses_strictly() {
        // D-149: keyboard first - the picker's path line is ready unless the config says no.
        assert!(parse("", "t").ui_picker_path_line);
        assert!(!parse("[ui]\npicker_path_line = false\n", "t").ui_picker_path_line);
        // D-150: alerts are amber unless `[colors] alert` says otherwise.
        assert_eq!(parse("", "t").palette.alert, [0xff, 0xb0, 0x00]);
        assert_eq!(
            parse("[colors]\nalert = \"#ff5c5c\"\n", "t").palette.alert,
            [0xff, 0x5c, 0x5c]
        );
        assert_eq!(parse("", "t").ui_chrome, crate::chrome::Chrome::Minimal);
        let cfg = parse("[ui]\nchrome = \"toolbar\"\n", "t");
        assert_eq!(cfg.ui_chrome, crate::chrome::Chrome::Toolbar);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        // an unknown value warns and runs minimal; an unknown key warns
        let cfg = parse("[ui]\nchrome = \"bars\"\ntheme = \"x\"\n", "t");
        assert_eq!(cfg.ui_chrome, crate::chrome::Chrome::Minimal);
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
    }

    #[test]
    fn the_first_run_write_never_replaces_a_config_and_advances_the_marker() {
        let dir = std::env::temp_dir().join(format!("blik-first-run-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        let file = dir.join("config").join("config.toml");
        let marker = dir.join("state").join("config-template-id");
        let got = write_first_run_at(
            &file,
            Some(&marker),
            crate::chrome::Chrome::Full,
            Some(32_100),
        )
        .unwrap();
        assert_eq!(got, file);
        let text = std::fs::read_to_string(&file).unwrap();
        let cfg = parse(&text, "t");
        assert_eq!(cfg.ui_chrome, crate::chrome::Chrome::Full);
        assert_eq!(cfg.decode_max_mb, 8192, "a quarter of 32 GiB");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), template_id());
        // a second answer finds the file there: an error, the first file untouched
        let err = write_first_run_at(&file, Some(&marker), crate::chrome::Chrome::Menus, None);
        assert!(err.is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        // the next start sees the marker current: no config.toml.new
        assert_eq!(
            write_update_at(&marker, &file, DEFAULT_CONFIG, &template_id()),
            None
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn plugins_ipc_and_the_auto_socket_parse_and_warn() {
        let cfg = parse("", "t");
        assert!(cfg.plugins_ipc && !cfg.ipc_server_auto);
        let cfg = parse("[plugins]\nipc = false\n[ipc]\nserver = \"auto\"\n", "t");
        assert!(!cfg.plugins_ipc && cfg.ipc_server_auto);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[ipc]\nserver = \"on\"\nsocket = \"x\"\n", "t");
        assert!(!cfg.ipc_server_auto);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:3: [ipc] socket is not a blik setting"]
        );
    }

    #[test]
    fn plugins_wasm_and_histogram_parse() {
        let cfg = parse("", "t");
        assert!(cfg.plugins_wasm && cfg.plugins_histogram && cfg.plugins_shake && cfg.plugins_tilt);
        assert!(
            cfg.plugins_phone
                && cfg.plugins_genre
                && cfg.plugins_colours
                && cfg.plugins_screenshot
                && cfg.plugins_xmp
        );
        assert!(
            cfg.plugins_lut && cfg.plugins_peaking && cfg.plugins_assess && cfg.plugins_brisque
        );
        let cfg = parse(
            "[plugins]\nwasm = false\nhistogram = false\nshake = false\ntilt = false\nphone = false\n\
             genre = false\n\
             colours = false\nscreenshot = false\nxmp = false\nlut = false\npeaking = false\n\
             assess = false\nbrisque = false\nvideo = false\n",
            "t",
        );
        assert!(!cfg.plugins_wasm && !cfg.plugins_histogram && !cfg.plugins_video);
        assert!(
            !cfg.plugins_shake
                && !cfg.plugins_tilt
                && !cfg.plugins_phone
                && !cfg.plugins_colours
                && !cfg.plugins_genre
        );
        assert!(!cfg.plugins_screenshot && !cfg.plugins_xmp && !cfg.plugins_lut);
        assert!(!cfg.plugins_peaking && !cfg.plugins_assess && !cfg.plugins_brisque);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[plugins]\nhistogram = 3\n", "t");
        assert!(cfg.plugins_histogram);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn plugins_http_and_the_url_cap_parse_and_warn() {
        let cfg = parse("", "t");
        assert!(cfg.plugins_http);
        assert_eq!(cfg.http_max_mb, 200);
        let cfg = parse("[plugins]\nhttp = false\n[http]\nmax_mb = 50\n", "t");
        assert!(!cfg.plugins_http);
        assert_eq!(cfg.http_max_mb, 50);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[plugins]\nhttps = false\n[http]\nmax_mb = 0\n", "t");
        assert!(cfg.plugins_http);
        assert_eq!(cfg.http_max_mb, 200);
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:2: [plugins] https is not a blik setting"]
        );
    }

    #[test]
    fn edit_undo_keys_parse_and_warn() {
        use crate::edit_undo::UndoMode;
        let cfg = parse("", "t");
        assert_eq!(cfg.edit_undo, UndoMode::Trash);
        assert_eq!(cfg.edit_undo_memory_mb, 512);
        let cfg = parse("[edit]\nundo = \"memory\"\nundo_memory_mb = 64\n", "t");
        assert_eq!(cfg.edit_undo, UndoMode::Memory);
        assert_eq!(cfg.edit_undo_memory_mb, 64);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let cfg = parse("[edit]\nundo = \"bin\"\nundo_memory_mb = 0\n", "t");
        assert_eq!(cfg.edit_undo, UndoMode::Trash);
        assert_eq!(cfg.edit_undo_memory_mb, 512);
        assert_eq!(cfg.warnings.len(), 2, "{:?}", cfg.warnings);
        assert!(
            cfg.warnings[0].contains("trash | memory | off"),
            "{:?}",
            cfg.warnings
        );
    }

    #[test]
    fn edit_section_parses_and_clamps() {
        let cfg = parse(
            "[edit]\njpeg_lossy_fallback = false\njpeg_fallback_quality = 80\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert!(!cfg.edit_jpeg_lossy_fallback);
        assert_eq!(cfg.edit_jpeg_fallback_quality, 80);
        // Out-of-range quality warns and falls back to the default.
        let cfg = parse("[edit]\njpeg_fallback_quality = 0\n", "t");
        assert_eq!(
            cfg.edit_jpeg_fallback_quality,
            crate::edit::DEFAULT_JPEG_FALLBACK_QUALITY
        );
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
    }

    #[test]
    fn sheet_table_parses_and_warns_on_bad_values() {
        let cfg = parse(
            "[sheet]\ntheme = \"dark\"\nbackground = \"230,230,230\"\nink = \"#ffffff\"\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(
            cfg.sheet,
            SheetConfig {
                theme: Some("dark".into()),
                background: Some([230; 3]),
                ink: Some([255; 3]),
            }
        );
        let bad = parse(
            "[sheet]\ntheme = \"explorer\"\nbackground = \"300,0,0\"\nborder = 1\n",
            "t",
        );
        assert_eq!(bad.sheet, SheetConfig::default());
        assert_eq!(bad.warnings.len(), 2, "{:?}", bad.warnings);
        assert_eq!(
            bad.errors,
            vec!["config: t:4: [sheet] border is not a blik setting"]
        );
        // the colours: a flag over the table, the table over the theme's own
        let t = cfg.sheet.resolve(Some("print"), None, Some([1, 2, 3]));
        let print = crate::sheet::Theme::preset("print").unwrap();
        assert_eq!(t.background, [230; 3]);
        assert_eq!(t.ink, [1, 2, 3]);
        assert_eq!(t.frame, print.frame);
        assert_eq!(
            SheetConfig::default().resolve(None, None, None),
            crate::sheet::Theme::preset(crate::sheet::THEMES[0]).unwrap()
        );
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

    #[test]
    fn session_section_defaults_parses_and_warns() {
        let cfg = parse("", "t");
        assert!(cfg.session_resume);
        assert_eq!(cfg.session_remember, DEFAULT_SESSION_REMEMBER);
        let cfg = parse("[session]\nresume = false\nremember = 7\n", "t");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!((cfg.session_resume, cfg.session_remember), (false, 7));
        let cfg = parse("[session]\nremember = 0\nresum = true\n", "t");
        assert_eq!(cfg.warnings.len(), 1, "out of range: {:?}", cfg.warnings);
        assert_eq!(
            cfg.errors,
            vec!["config: t:3: [session] resum is not a blik setting"]
        );
        assert_eq!(cfg.session_remember, DEFAULT_SESSION_REMEMBER);
    }

    #[test]
    fn tree_section_parses_and_clamps() {
        let cfg = parse(
            "[tree]\ncounts = false\nwidth = 420\nrecent = 0\nopen_on_start = true\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert!(!cfg.tree_counts && cfg.tree_open_on_start);
        assert_eq!((cfg.tree_width, cfg.tree_recent), (420, 0));
        let cfg = parse(
            "[tree]\nwidth = 10\nrecent = \"many\"\nshow_hidden = 1\n",
            "t",
        );
        assert_eq!(cfg.warnings.len(), 3, "{:?}", cfg.warnings);
        assert_eq!(
            (cfg.tree_width, cfg.tree_recent),
            (DEFAULT_TREE_WIDTH, DEFAULT_TREE_RECENT)
        );
        assert!(!cfg.tree_show_hidden);
        let cfg = parse(
            "[keys.tree]\nj = \"tree_down\"\nx = \"set_target_4\"\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(
            cfg.keymap
                .lookup(Mode::Tree, &crate::KeyChord::plain(crate::Key::Char('x'))),
            Some(crate::Command::SetTarget(4))
        );
    }

    #[test]
    fn targets_state_roundtrips_and_overlays_slot_by_slot() {
        let dir = std::env::temp_dir().join(format!("blik-targets-state-{}", std::process::id()));
        crate::testutil::remove_tree(&dir);
        let file = dir.join("targets.toml");
        let mut saved = no_targets();
        saved[0] = Some(PathBuf::from("/keep"));
        saved[4] = Some(PathBuf::from("/with space/print"));
        save_targets_to(&file, &saved).unwrap();
        assert!(!dir.join("targets.toml.tmp").exists(), "renamed into place");
        let mut targets = no_targets();
        targets[0] = Some(PathBuf::from("/from-config"));
        targets[2] = Some(PathBuf::from("/config-only"));
        let mut warnings = Vec::new();
        overlay_targets_from(&file, &mut targets, &mut warnings);
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(
            targets[0],
            Some(PathBuf::from("/keep")),
            "the saved slot wins"
        );
        assert_eq!(
            targets[2],
            Some(PathBuf::from("/config-only")),
            "an unsaved slot keeps config"
        );
        assert_eq!(targets[4], Some(PathBuf::from("/with space/print")));
        // missing file: silent no-op; broken file: one warning, nothing applied
        overlay_targets_from(&dir.join("nope.toml"), &mut targets, &mut warnings);
        assert!(warnings.is_empty());
        std::fs::write(&file, "[targets\n").unwrap();
        overlay_targets_from(&file, &mut targets, &mut warnings);
        assert_eq!(warnings.len(), 1);
        assert_eq!(targets[0], Some(PathBuf::from("/keep")));
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn targets_parse_slots_and_expand_tilde() {
        let mut warnings = Vec::new();
        let text = "[targets]\n1 = \"/abs/keep\"\n3 = \"~/pics/print\"\n0 = \"/bad/slot\"\n";
        let t = targets_from_toml(&table(text), "test", &mut warnings);
        assert_eq!(t[0], Some(PathBuf::from("/abs/keep")));
        let expected3 = std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("pics/print"))
            .unwrap_or_else(|| PathBuf::from("~/pics/print"));
        assert_eq!(t[2], Some(expected3), "slot 3 -> index 2, tilde expanded");
        assert!(t[1].is_none(), "slot 2 unset");
        assert!(
            warnings.iter().any(|w| w.contains("slot '0'")),
            "slot 0 is out of range and warns"
        );
    }

    #[test]
    fn perf_cache_mb_parses_defaults_and_clamps() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| {
            perf_integer(
                &table(text),
                "cache_mb",
                &CACHE_MB_RANGE,
                DEFAULT_CACHE_MB,
                "t",
                w,
            )
        };
        assert_eq!(get("[perf]\ncache_mb = 1024\n", &mut w), 1024);
        assert_eq!(get("[perf]\nthumb_workers = 2\n", &mut w), DEFAULT_CACHE_MB);
        assert!(w.is_empty());
        assert_eq!(get("[perf]\ncache_mb = 8\n", &mut w), DEFAULT_CACHE_MB);
        assert_eq!(get("[perf]\ncache_mb = 1e9\n", &mut w), DEFAULT_CACHE_MB);
        assert_eq!(w.len(), 2, "out of range + non-integer each warn once");
        assert!(w[0].contains("cache_mb 8 is out of 32..4096"), "{}", w[0]);
        // parse() wires it up + the key is known (no typo warning)
        let cfg = parse("[perf]\ncache_mb = 512\n", "t");
        assert_eq!(cfg.cache_mb, 512);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
    }

    #[test]
    fn decode_max_is_a_quarter_of_the_ram_in_whole_gib() {
        // MemTotal in MiB as the kernel reports it, a little under the installed size
        for (ram, want) in [
            (1_900, 512),     // 2 GB
            (7_800, 2048),    // 8 GB
            (15_900, 4096),   // 16 GB
            (32_100, 8192),   // 32 GB
            (64_200, 16128),  // 64 GB with 1.3 GiB reserved: 63 GiB
            (65_100, 16384),  // 64 GB with less reserved
            (94_104, 23552),  // 92 GiB (this box: 96 GB, part taken by the iGPU)
            (515_000, 65536), // 512 GB: the range's top
            (200, 256),       // the range's floor
        ] {
            assert_eq!(decode_max_for_ram(Some(ram)), want, "{ram} MiB");
        }
        assert_eq!(decode_max_for_ram(None), DEFAULT_DECODE_MAX_MB);
    }

    #[test]
    fn mem_total_reads_the_kernel_line_and_nothing_else() {
        let meminfo = "MemFree:         1000 kB\nMemTotal:       96363216 kB\nSwapTotal: 0 kB\n";
        assert_eq!(mem_total_mib(meminfo), Some(94_104));
        assert_eq!(
            mem_total_mib("MemFree: 1000 kB\n"),
            None,
            "no MemTotal line"
        );
        assert_eq!(mem_total_mib("MemTotal: lots kB\n"), None, "not a number");
        assert_eq!(mem_total_mib("MemTotal: 1000 MB\n"), None, "not in kB");
        assert_eq!(mem_total_mib(""), None);
    }

    #[test]
    fn machine_config_sets_the_ceiling_once_and_keeps_the_rest() {
        assert_eq!(DEFAULT_CONFIG.matches(TEMPLATE_PERF).count(), 1);
        let text = machine_config(DEFAULT_CONFIG, Some(94_104));
        let cfg = parse(&text, "t");
        assert_eq!(cfg.decode_max_mb, 23552);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert!(text.contains("decode_max_mb = 23552  # a quarter of this machine's RAM (92 GiB)"));
        assert_eq!(
            cfg.cache_mb, DEFAULT_CACHE_MB,
            "the other perf lines stay comments"
        );
        assert_eq!(machine_config(DEFAULT_CONFIG, None), DEFAULT_CONFIG);
    }

    #[test]
    fn perf_decode_max_mb_parses_defaults_and_falls_back() {
        assert_eq!(parse("", "t").decode_max_mb, DEFAULT_DECODE_MAX_MB);
        let cfg = parse("[perf]\ndecode_max_mb = 8192\n", "t");
        assert_eq!(cfg.decode_max_mb, 8192);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let low = parse("[perf]\ndecode_max_mb = 100\n", "t");
        assert_eq!(low.decode_max_mb, DEFAULT_DECODE_MAX_MB);
        assert!(
            low.warnings[0].contains("decode_max_mb 100 is out of 256..65536"),
            "{:?}",
            low.warnings
        );
    }

    #[test]
    fn perf_thumb_workers_parses_defaults_and_clamps() {
        let mut w = Vec::new();
        // a valid value is taken verbatim
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = 14\n"), "t", &mut w),
            14
        );
        assert!(w.is_empty());
        // unset -> default, no warning
        assert_eq!(
            perf_thumb_workers(&table("[keys.viewer]\nq = \"quit\"\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert!(w.is_empty());
        // out of range / non-integer -> default, with a warning each
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = 0\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = 999\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(
            perf_thumb_workers(&table("[perf]\nthumb_workers = \"lots\"\n"), "t", &mut w),
            DEFAULT_THUMB_WORKERS
        );
        assert_eq!(w.len(), 3, "each invalid value warns once");
    }

    #[test]
    fn perf_thumb_cache_defaults_off_and_turns_on() {
        assert!(!parse("", "t").perf_thumb_cache);
        assert!(parse("[perf]\nthumb_cache = true\n", "t").perf_thumb_cache);
        let bad = parse("[perf]\nthumb_cache = \"yes\"\n", "t");
        assert!(!bad.perf_thumb_cache, "a bad value keeps the default");
        assert_eq!(bad.warnings.len(), 1, "{:?}", bad.warnings);
    }

    #[test]
    fn perf_gpu_defaults_on_and_turns_off() {
        assert!(parse("", "t").perf_gpu);
        assert!(!parse("[perf]\ngpu = false\n", "t").perf_gpu);
        let bad = parse("[perf]\ngpu = \"no\"\n", "t");
        assert!(bad.perf_gpu, "a bad value keeps the default");
        assert_eq!(bad.warnings.len(), 1, "{:?}", bad.warnings);
    }

    #[test]
    fn grid_names_their_format_and_the_line() {
        let c = parse("", "t");
        assert_eq!((c.grid_names, c.grid_line), (false, true));
        assert_eq!(c.grid_name_format, crate::cell_name::Format::default());
        let c = parse(
            "[grid]\nnames = true\nline = false\nname_format = \"{name} {dims}\"\n",
            "t",
        );
        assert!(c.grid_names && !c.grid_line && c.warnings.is_empty());
        assert!(c.grid_name_format.reads_files());
        let c = parse("[grid]\nname_format = \"$name\"\n", "t");
        assert_eq!(c.grid_name_format, crate::cell_name::Format::default());
        assert!(
            c.warnings.len() == 1 && c.warnings[0].contains("[grid] name_format"),
            "{:?}",
            c.warnings
        );
    }

    #[test]
    fn bursts_have_a_line_unless_the_config_says_otherwise() {
        use crate::burst::Show;
        let c = parse("", "t");
        assert_eq!((c.grid_bursts, c.grid_burst_gap_s), (Show::Line, 1));
        let c = parse("[grid]\nbursts = \"folded\"\nburst_gap_s = 0\n", "t");
        assert_eq!((c.grid_bursts, c.grid_burst_gap_s), (Show::Folded, 0));
        assert_eq!(
            parse("[grid]\nbursts = \"off\"\n", "t").grid_bursts,
            Show::Off
        );
        let bad = parse("[grid]\nbursts = \"on\"\nburst_gap_s = 11\n", "t");
        assert_eq!((bad.grid_bursts, bad.grid_burst_gap_s), (Show::Line, 1));
        assert_eq!(bad.warnings.len(), 2, "{:?}", bad.warnings);
    }

    #[test]
    fn the_tree_starts_at_the_places_the_root_or_the_folder() {
        use crate::tree::Start;
        let c = parse("", "t");
        assert_eq!((c.tree_start, c.tree_count_below), (Start::Places, false));
        for (v, start) in [
            ("places", Start::Places),
            ("root", Start::Root),
            ("folder", Start::Folder),
        ] {
            let c = parse(
                &format!("[tree]\nstart = \"{v}\"\ncount_below = true\n"),
                "t",
            );
            assert_eq!((c.tree_start, c.warnings.len()), (start, 0), "{v}");
            assert!(c.tree_count_below);
        }
        let c = parse("[tree]\nstart = \"home\"\n", "t");
        assert_eq!((c.tree_start, c.warnings.len()), (Start::Places, 1));
    }

    #[test]
    fn grid_shape_is_the_folders_or_rows() {
        assert!(!parse("", "t").grid_rows);
        for (v, rows) in [("folder", false), ("rows", true)] {
            let c = parse(&format!("[grid]\nshape = \"{v}\"\n"), "t");
            assert_eq!((c.grid_rows, c.warnings.len()), (rows, 0), "{v}");
        }
        let c = parse("[grid]\nshape = \"square\"\n", "t");
        assert!(!c.grid_rows && c.warnings.len() == 1, "{:?}", c.warnings);
    }

    #[test]
    fn grid_cell_holds_its_range_and_names_the_line() {
        assert_eq!(parse("", "t").grid_cell, DEFAULT_GRID_CELL);
        for n in [96, 200, 512] {
            let c = parse(&format!("[grid]\ncell = {n}\n"), "t");
            assert_eq!((c.grid_cell, c.warnings.len()), (n, 0), "{n}");
        }
        for bad in ["95", "513", "\"big\""] {
            let c = parse(&format!("[grid]\ncell = {bad}\n"), "t");
            assert_eq!(c.grid_cell, DEFAULT_GRID_CELL, "{bad}");
            assert_eq!(c.warnings.len(), 1, "{bad}: {:?}", c.warnings);
            assert!(c.warnings[0].contains("[grid] cell"), "{:?}", c.warnings);
        }
    }

    #[test]
    fn grid_video_slideshow_parses_defaults_and_warns() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| grid_slideshow_from_toml(&table(text), "t", w);
        assert_eq!(get("", &mut w), GridSlideshow::Selected);
        for (v, want) in [
            ("selected", GridSlideshow::Selected),
            ("Hover", GridSlideshow::Hover),
            ("both", GridSlideshow::Both),
            ("off", GridSlideshow::Off),
        ] {
            let text = format!("[grid]\nvideo_slideshow = \"{v}\"\n");
            assert_eq!(get(&text, &mut w), want, "{v}");
        }
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(
            get("[grid]\nvideo_slideshow = \"always\"\n", &mut w),
            GridSlideshow::Selected
        );
        assert_eq!(
            get("[grid]\nvideo_slideshow = true\n", &mut w),
            GridSlideshow::Selected
        );
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(
            w[0].contains("'always'") && w[0].contains("using selected"),
            "{w:?}"
        );
        // which cells flip per value
        assert!(GridSlideshow::Selected.selected() && !GridSlideshow::Selected.hover());
        assert!(!GridSlideshow::Hover.selected() && GridSlideshow::Hover.hover());
        assert!(GridSlideshow::Both.selected() && GridSlideshow::Both.hover());
        assert!(!GridSlideshow::Off.selected() && !GridSlideshow::Off.hover());
        // the whole parse: a known table and key, no unknown-key warning
        let cfg = parse("[grid]\nvideo_slideshow = \"off\"\n", "t");
        assert_eq!(cfg.grid_video_slideshow, GridSlideshow::Off);
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
    }

    #[test]
    fn video_tiles_keys_parse_and_warn() {
        let cfg = parse(
            "[video]\ntiles = 4\ntiles_layout = \"grid\"\ntile_sound = \"all\"\n",
            "t",
        );
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.video_tiles, 4);
        assert_eq!(cfg.video_tile_sound, TileSound::All);
        // T-271 (D-313): the pointer focuses a tile by default; "click" keeps the click only
        assert_eq!(cfg.video_tile_focus, TileFocus::Pointer);
        let click = parse("[video]\ntile_focus = \"click\"\n", "t");
        assert!(click.video_tile_focus == TileFocus::Click && click.warnings.is_empty());
        let odd = parse("[video]\ntile_focus = \"hover\"\n", "t");
        assert!(odd.video_tile_focus == TileFocus::Pointer && odd.warnings.len() == 1);
        // T-344 (D-336): the outline stays by default; seconds hide it; a negative or a word warns
        assert_eq!(cfg.video_tile_outline_secs, 0.0);
        let secs = parse("[video]\ntile_outline_secs = 3\n", "t");
        assert!(secs.video_tile_outline_secs == 3.0 && secs.warnings.is_empty());
        let half = parse("[video]\ntile_outline_secs = 0.5\n", "t");
        assert!(half.video_tile_outline_secs == 0.5 && half.warnings.is_empty());
        // T-364 (D-358): the bar at the bottom by default; each edge and off by name; a stray word warns
        assert_eq!(cfg.video_tiles_bar, TilesBar::Bottom);
        for (name, want) in TilesBar::NAMES.iter().zip([
            TilesBar::Bottom,
            TilesBar::Top,
            TilesBar::Left,
            TilesBar::Right,
            TilesBar::Off,
        ]) {
            let c = parse(&format!("[video]\ntiles_bar = \"{name}\"\n"), "t");
            assert!(c.video_tiles_bar == want && c.warnings.is_empty(), "{name}");
        }
        let odd = parse("[video]\ntiles_bar = \"middle\"\n", "t");
        assert!(odd.video_tiles_bar == TilesBar::Bottom && odd.warnings.len() == 1);
        // T-477: tile_ui left; a config that still has it starts, and hears what a tile has instead
        for name in ["uosc", "blik"] {
            let c = parse(&format!("[video]\ntile_ui = \"{name}\"\n"), "t");
            assert!(c.errors.is_empty() && c.warnings.len() == 1, "{name}");
            assert!(
                c.warnings[0].contains("blik's own strip"),
                "{:?}",
                c.warnings
            );
        }
        for odd in ["-1", "\"soon\""] {
            let bad = parse(&format!("[video]\ntile_outline_secs = {odd}\n"), "t");
            assert!(
                bad.video_tile_outline_secs == 0.0 && bad.warnings.len() == 1,
                "{odd}: {:?}",
                bad.warnings
            );
        }
        assert!(cfg.video_tile_fill_pause);
        let play = parse("[video]\ntile_fill = \"play\"\n", "t");
        assert!(!play.video_tile_fill_pause && play.warnings.is_empty());
        // T-217 (D-296): clip screens' framedrop, "no" by default, mpv's "vo" when asked
        assert_eq!(cfg.video_clip_framedrop, "no");
        let vo = parse("[video]\nclip_framedrop = \"vo\"\n", "t");
        assert!(vo.video_clip_framedrop == "vo" && vo.warnings.is_empty());
        let bad = parse("[video]\nclip_framedrop = \"decoder\"\n", "t");
        assert!(bad.video_clip_framedrop == "no" && !bad.warnings.is_empty());
        // T-266 (D-308): the frame ring's budget, 512 MiB by default, 0 off, larger allowed
        assert_eq!(cfg.video_clip_back_frames_mib, 512);
        for (text, want, warns) in [
            ("0", 0, false),
            ("4096", 4096, false),
            ("-1", 512, true),
            ("\"lots\"", 512, true),
            ("2000000", 512, true),
        ] {
            let c = parse(&format!("[video]\nclip_back_frames_mib = {text}\n"), "t");
            assert_eq!(c.video_clip_back_frames_mib, want, "{text}");
            assert_eq!(!c.warnings.is_empty(), warns, "{text}: {:?}", c.warnings);
        }
        // T-170's two (D-229)
        for (name, kind) in [
            ("centre", crate::collage::Layout::Centre),
            ("best", crate::collage::Layout::Best),
        ] {
            let cfg = parse(&format!("[video]\ntiles_layout = \"{name}\"\n"), "t");
            assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
            assert_eq!(cfg.video_tiles_layout, kind);
        }
        // out of 1 ..= 99 (T-416), a picture collage layout, a wrong sound: each warns, defaults kept
        let bad = parse(
            "[video]\ntiles = 100\ntiles_layout = \"masonry\"\ntile_sound = \"one\"\n",
            "t",
        );
        assert_eq!(bad.warnings.len(), 3, "{:?}", bad.warnings);
        assert_eq!(bad.video_tiles, crate::tiles::DEFAULT_TILES);
        assert_eq!(bad.video_tiles_layout, crate::collage::Layout::Grid);
        assert_eq!(bad.video_tile_sound, TileSound::Focused);
        assert_eq!(parse("[video]\ntiles = 0\n", "t").warnings.len(), 1);
        // the picture collage keeps its four: a tile layout there warns and is left out
        let pics = parse("[collage]\nlayouts = [\"centre\", \"grid\"]\n", "t");
        assert_eq!(pics.collage.layouts, vec![crate::collage::Layout::Grid]);
        assert_eq!(pics.warnings.len(), 1, "{:?}", pics.warnings);
    }

    #[test]
    fn tile_sound_names_round_trip_and_refuse_others() {
        // `--tile-sound` (T-176, D-230) and `[video] tile_sound` take the same two words
        assert_eq!(TileSound::from_name("all"), Some(TileSound::All));
        assert_eq!(TileSound::from_name("focused"), Some(TileSound::Focused));
        for bad in ["All", "one", "", "mute"] {
            assert_eq!(TileSound::from_name(bad), None, "{bad}");
        }
        assert!(TileSound::NAMES
            .iter()
            .all(|n| TileSound::from_name(n).is_some()));
    }

    #[test]
    fn video_at_end_parses_defaults_and_warns() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| video_at_end_from_toml(&table(text), "t", w);
        assert_eq!(get("", &mut w), VideoEnd::Next);
        assert_eq!(get("[video]\nat_end = \"stay\"\n", &mut w), VideoEnd::Stay);
        assert_eq!(get("[video]\nat_end = \"Next\"\n", &mut w), VideoEnd::Next);
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(get("[video]\nat_end = \"loop\"\n", &mut w), VideoEnd::Next);
        assert_eq!(get("[video]\nat_end = 1\n", &mut w), VideoEnd::Next);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(w[0].contains("next | stay"), "{w:?}");
        assert_eq!(
            parse("[video]\nfoo = 1\n", "t").errors,
            vec!["config: t:2: [video] foo is not a blik setting"]
        );
    }

    #[test]
    fn video_hint_parses_defaults_and_warns() {
        assert!(parse("", "t").video_hint_once);
        let help = parse("[video]\nhint = \"help\"\n", "t");
        assert!(!help.video_hint_once);
        assert!(help.warnings.is_empty(), "{:?}", help.warnings);
        for bad in ["[video]\nhint = \"off\"\n", "[video]\nhint = true\n"] {
            let c = parse(bad, "t");
            assert!(c.video_hint_once, "{bad}");
            assert!(
                c.warnings
                    .iter()
                    .any(|x| x.contains("hint must be one of once | help")),
                "{bad}: {:?}",
                c.warnings
            );
        }
    }

    #[test]
    fn perf_renderer_parses_defaults_and_warns() {
        let mut w = Vec::new();
        let get = |text: &str, w: &mut Vec<String>| perf_renderer_from_toml(&table(text), "t", w);
        assert_eq!(get("", &mut w), None);
        assert_eq!(
            get("[perf]\nrenderer = \"gl\"\n", &mut w),
            Some(Renderer::Gl)
        );
        assert_eq!(
            get("[perf]\nrenderer = \"Vulkan-Performance\"\n", &mut w),
            Some(Renderer::VulkanPerformance)
        );
        assert_eq!(
            get("[perf]\nrenderer = \"glow\"\n", &mut w),
            Some(Renderer::Glow)
        );
        assert_eq!(
            get("[perf]\nrenderer = \"vulkan\"\n", &mut w),
            Some(Renderer::Vulkan)
        );
        assert!(w.is_empty(), "{w:?}");
        assert_eq!(get("[perf]\nrenderer = \"metal\"\n", &mut w), None);
        assert_eq!(get("[perf]\nrenderer = 1\n", &mut w), None);
        assert_eq!(w.len(), 2, "{w:?}");
        assert!(
            w[0].contains("vulkan | vulkan-performance | gl | glow"),
            "{}",
            w[0]
        );
    }

    #[test]
    fn section_bools_parse_and_default() {
        let mut w = Vec::new();
        let arm = |text: &str, w: &mut Vec<String>| {
            section_bool(&table(text), "cull", "arm_on_start", false, "t", w)
        };
        let click = |text: &str, w: &mut Vec<String>| {
            section_bool(&table(text), "mouse", "click_navigates", true, "t", w)
        };
        assert!(arm("[cull]\narm_on_start = true\n", &mut w));
        assert!(!arm("[cull]\narm_on_start = false\n", &mut w));
        assert!(!click("[mouse]\nclick_navigates = false\n", &mut w));
        // unset -> the default (locked / clicks on), no warning
        assert!(!arm("[perf]\nthumb_workers = 6\n", &mut w));
        assert!(click("[cull]\narm_on_start = true\n", &mut w));
        assert!(w.is_empty());
        // non-boolean -> the default, with a warning each
        assert!(!arm("[cull]\narm_on_start = \"yes\"\n", &mut w));
        assert!(click("[mouse]\nclick_navigates = 1\n", &mut w));
        assert_eq!(w.len(), 2);
    }

    #[test]
    fn view_sort_parses_and_defaults() {
        let mut w = Vec::new();
        assert_eq!(
            view_sort_from_toml(
                &table("[view]\nsort = \"mtime\"\nsort_reverse = true\n"),
                "t",
                &mut w
            ),
            (SortKey::MTime, true)
        );
        assert!(w.is_empty());
        // unset -> (Natural, false), no warning
        assert_eq!(
            view_sort_from_toml(&table("[perf]\nthumb_workers = 6\n"), "t", &mut w),
            (SortKey::Natural, false)
        );
        assert!(w.is_empty());
        // bad sort + bad reverse -> defaults, two warnings
        assert_eq!(
            view_sort_from_toml(
                &table("[view]\nsort = \"bogus\"\nsort_reverse = 3\n"),
                "t",
                &mut w
            ),
            (SortKey::Natural, false)
        );
        assert_eq!(w.len(), 2);
    }

    #[test]
    fn view_slideshow_secs_parses_defaults_and_rejects_the_absurd() {
        let mut w = Vec::new();
        let secs = |text: &str, w: &mut Vec<String>| view_slideshow_secs(&table(text), "t", w);
        assert!((secs("[view]\nslideshow_secs = 2.5\n", &mut w) - 2.5).abs() < 1e-6);
        assert!((secs("[view]\nslideshow_secs = 10\n", &mut w) - 10.0).abs() < 1e-6);
        assert!(w.is_empty());
        // unset -> default, no warning
        assert!((secs("[cull]\narm_on_start = true\n", &mut w) - 4.0).abs() < 1e-6);
        assert!(w.is_empty());
        // too small / too big / non-finite / wrong type -> default, with a warning each. `1e300` as f32 is
        // infinity and `inf` is legal TOML: either would panic the front-end's Duration.
        for bad in [
            "[view]\nslideshow_secs = 0.01\n",
            "[view]\nslideshow_secs = 1e300\n",
            "[view]\nslideshow_secs = inf\n",
            "[view]\nslideshow_secs = nan\n",
            "[view]\nslideshow_secs = \"fast\"\n",
        ] {
            let v = secs(bad, &mut w);
            assert!((v - 4.0).abs() < 1e-6 && v.is_finite(), "{bad}");
        }
        assert_eq!(w.len(), 5);
    }

    #[test]
    fn video_info_fields_parse_warn_and_default() {
        let mut w = Vec::new();
        assert_eq!(
            field_list_from_toml(
                &table("[info]\nvideo_fields = [\"name\", \"colour\", \"nope\", \"FPS\"]\n"),
                "video_fields",
                default_video_info_fields,
                "t",
                &mut w,
            ),
            vec![
                VideoInfoField::Name,
                VideoInfoField::Colour,
                VideoInfoField::Fps
            ]
        );
        assert_eq!(
            w,
            vec!["config: t [info] unknown video info field 'nope'".to_string()]
        );
        let cfg = parse("[info]\nfields = [\"name\"]\n", "t");
        assert_eq!(cfg.video_info_fields, default_video_info_fields());
        assert_eq!(cfg.video_info_fields.len(), 12);
    }

    #[test]
    fn full_info_fields_parse_warn_and_default() {
        let mut w = Vec::new();
        assert_eq!(
            field_list_from_toml(
                &table("[info]\nfull_fields = [\"camera\", \"ISO\", \"nope\", \"plugins\", \"shutter\"]\n"),
                "full_fields",
                default_full_info_fields,
                "t",
                &mut w,
            ),
            vec![
                InfoField::Camera,
                InfoField::Iso,
                InfoField::Plugins,
                InfoField::Exposure
            ]
        );
        assert_eq!(w.len(), 1, "{w:?}");
        assert!(w[0].contains("unknown info field 'nope'"), "{w:?}");
        let full = default_full_info_fields();
        assert_eq!(full.len(), 21);
        assert!(full.contains(&InfoField::Colour), "the colour line (T-052)");
        assert!(
            default_info_fields().iter().all(|f| full.contains(f)),
            "full holds short"
        );
        assert_eq!(full.last(), Some(&InfoField::Plugins));
        assert!(InfoField::Taken.reads_exif() && !InfoField::Rating.reads_exif());
    }

    #[test]
    fn info_fields_parse_select_warn_and_default() {
        let mut w = Vec::new();
        // a chosen list is taken in order
        assert_eq!(
            info_fields_from_toml(
                &table("[info]\nfields = [\"path\", \"size\", \"mtime\"]\n"),
                "t",
                &mut w
            ),
            vec![InfoField::Path, InfoField::Size, InfoField::MTime]
        );
        assert!(w.is_empty());
        // unset -> defaults, no warning
        assert_eq!(
            info_fields_from_toml(&table("[view]\nsort = \"name\"\n"), "t", &mut w),
            default_info_fields()
        );
        assert!(w.is_empty());
        // unknown names warn and are skipped; the rest survive
        assert_eq!(
            info_fields_from_toml(
                &table("[info]\nfields = [\"name\", \"bogus\"]\n"),
                "t",
                &mut w
            ),
            vec![InfoField::Name]
        );
        assert_eq!(w.len(), 1);
        // an explicit empty array = an empty overlay
        assert!(
            info_fields_from_toml(&table("[info]\nfields = []\n"), "t", &mut Vec::new()).is_empty()
        );
    }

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

    /// The template with every setting on: each `# ` line without its two characters, `##` prose
    /// dropped (standard rule 32).
    fn all_on(template: &str) -> String {
        template
            .lines()
            .map(|l| match l.strip_prefix("# ") {
                Some(setting) => setting,
                None if l.starts_with('#') => "",
                None => l,
            })
            .collect::<Vec<_>>()
            .join("\n")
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
         view.slideshow_hover_pause view.transparency view.fullscreen_fit view.strip_detect \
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
         video.single_ui video.hint video.tiles video.tiles_layout video.tile_sound video.tile_focus \
         video.tile_fill video.tile_outline_secs video.tiles_bar video.tiles_close_all_confirm \
         video.tiles_bar_hide_secs video.tile_ui \
         video.clip_framedrop \
         video.clip_back_frames_mib grid.video_slideshow grid.cell grid.shape grid.names grid.name_format grid.line grid.bursts grid.burst_gap_s \
         grid.stars ipc.server \
         http.max_mb clipboard.image_command clipboard.text_command organize.rename_pattern \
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

    #[test]
    fn every_direct_pick_binds_in_keys_and_shows_in_the_help() {
        // T-332: the palette holds no action a key cannot have; `?` lists a bound pick
        use crate::input::Command;
        let picks: Vec<Command> = Command::all()
            .into_iter()
            .filter(|c| {
                matches!(
                    c,
                    Command::OrderTo(_)
                        | Command::FilterTo(_)
                        | Command::CollageLayoutTo(_)
                        | Command::TilesLayoutTo(_)
                        | Command::Theme(_)
                )
            })
            .collect();
        assert_eq!(picks.len(), 4 + 4 + 4 + 3 + 4);
        let keys = "abcdefghijklmnopqrstuvwxyz";
        let mut text = String::from("[keys.viewer]\n");
        for (c, k) in picks.iter().zip(keys.chars()) {
            text.push_str(&format!("\"alt+ctrl+{k}\" = \"{}\"\n", c.name()));
        }
        let cfg = parse(&text, "t");
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        let help = cfg.keymap.bindings(Mode::Viewer);
        for c in &picks {
            assert!(help.iter().any(|(_, b)| b == c), "{} not in ?", c.name());
        }
    }

    #[test]
    fn keys_apply_in_file_order_with_a_same_key_warning() {
        use crate::input::{Key, KeyChord};
        let cfg = parse("[keys.viewer]\nescape = \"next\"\nesc = \"none\"\n", "t");
        assert_eq!(cfg.warnings.len(), 1, "{:?}", cfg.warnings);
        assert!(cfg.warnings[0].contains("same key"));
        assert_eq!(
            cfg.keymap.lookup(Mode::Viewer, &KeyChord::plain(Key::Esc)),
            None,
            "the later line (esc = none) won"
        );
    }

    #[test]
    fn load_reads_a_file_and_warns_only_for_a_missing_explicit_one() {
        let dir = scratch("load");
        let file = dir.join("config.toml");
        std::fs::write(
            &file,
            "[view]\nsort = \"size\"\n[perf]\nthumb_workers = 3\n",
        )
        .unwrap();
        let cfg = load(Some(&file));
        assert!(cfg.warnings.is_empty(), "{:?}", cfg.warnings);
        assert_eq!(cfg.sort, SortKey::Size);
        assert_eq!(cfg.thumb_workers, 3);
        assert_eq!(cfg.path.as_deref(), Some(file.as_path()));
        let missing = load(Some(&dir.join("nope.toml")));
        assert_eq!(missing.warnings.len(), 1, "an explicit missing file warns");
        assert!(missing.path.is_none());
        assert_eq!(missing.thumb_workers, DEFAULT_THUMB_WORKERS);
        crate::testutil::remove_tree(&dir);
    }

    #[test]
    fn template_id_is_stable_and_content_sensitive() {
        assert_eq!(template_id(), template_id());
        // (indirect) a different byte string hashes differently - guards the hash is content-based.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in b"different" {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        assert_ne!(format!("{h:016x}"), template_id());
    }

    fn scratch(name: &str) -> crate::testutil::Scratch {
        crate::testutil::Scratch::new("cfgtest", name)
    }

    #[test]
    fn init_writes_then_reports_exists() {
        let dir = scratch("init");
        let file = dir.join("config.toml");
        let text = machine_config(DEFAULT_CONFIG, Some(7_800));
        match init_at(&file, &text) {
            InitResult::Written(p) => assert_eq!(p, file),
            other => panic!(
                "expected Written, got {:?}",
                matches!(other, InitResult::Written(_))
            ),
        }
        assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
        assert_eq!(parse(&text, "t").decode_max_mb, 2048, "a quarter of 8 GiB");
        assert!(matches!(init_at(&file, &text), InitResult::Exists(_)));
    }

    #[test]
    fn upgrade_notice_writes_new_and_does_not_respawn() {
        let dir = scratch("upgrade");
        let marker = dir.join("config-template-id");
        let config = dir.join("config.toml");
        std::fs::write(&config, "user config").unwrap();

        // First run with a changed (empty marker) template + existing config -> writes .new, advances marker.
        let new = write_update_at(&marker, &config, "TEMPLATE-V1", "id-v1");
        assert_eq!(new, Some(config.with_file_name("config.toml.new")));
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "id-v1");

        // Delete .new; same id -> nothing respawns.
        std::fs::remove_file(config.with_file_name("config.toml.new")).unwrap();
        assert_eq!(
            write_update_at(&marker, &config, "TEMPLATE-V1", "id-v1"),
            None
        );
        assert!(!config.with_file_name("config.toml.new").exists());

        // A new id writes again.
        assert!(write_update_at(&marker, &config, "TEMPLATE-V2", "id-v2").is_some());
    }

    #[test]
    fn upgrade_notice_no_config_advances_marker_but_writes_nothing() {
        let dir = scratch("upgrade-noconfig");
        let marker = dir.join("config-template-id");
        let config = dir.join("config.toml"); // does not exist
        assert_eq!(write_update_at(&marker, &config, "T", "id"), None);
        assert_eq!(std::fs::read_to_string(&marker).unwrap(), "id"); // advanced anyway
    }
}
