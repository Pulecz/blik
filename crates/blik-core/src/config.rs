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
//!
//! This file finds the folders. `settings` holds what can be set, `read` reads it from the text, `strict` refuses what no
//! key knows, `theme` the colours, `write` what blik writes there itself.

pub mod draft;
pub mod edit;
pub mod pages;
pub mod programs;
mod read;
mod settings;
mod strict;
mod theme;
mod write;

use std::ffi::OsStr;
use std::path::PathBuf;

pub use read::{load, parse, parse_in};
pub use settings::{
    default_full_info_fields, default_info_fields, default_video_info_fields, BatchConfig,
    CollageConfig, GridSlideshow, InfoField, InfoShows, ListEnd, LoadedConfig, Loupe, LoupeForm,
    Renderer, SheetConfig, SingleUi, SlideshowConfig, TileFocus, TileSound, TilesBar, VideoEnd,
    VideoInfoField, WideColour, DEFAULT_CACHE_MB, DEFAULT_CLIP_BACK_FRAMES_MIB,
    DEFAULT_CROP_ASPECTS, DEFAULT_DECODE_MAX_MB, DEFAULT_GRID_CELL, DEFAULT_GROUP_GAP_S,
    DEFAULT_OPEN_FOLDER_LIMIT, DEFAULT_SESSION_REMEMBER, DEFAULT_THUMB_WORKERS,
    DEFAULT_TREE_RECENT, DEFAULT_TREE_WIDTH, GRID_CELL_RANGE, LOG_EVENTS_DEFAULT,
};
#[cfg(test)]
pub(crate) use strict::KNOWN_TABLES;
pub use theme::{
    blend, contrast, own_themes, parse_hex_color, parse_theme, read_theme, switch_theme, Palette,
    States, COLOR_KEYS, DEFAULT_THEME, THEMES,
};
pub use write::{
    decode_max_for_ram, init, maybe_write_template_update, overlay_targets_state,
    save_targets_state, targets_state_file, template_id, write_first_run, InitResult,
};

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

/// Where a folder is when neither variable names it: the variable with its parent, and the way from there.
type Base = (&'static str, &'static str);
const CONFIG_BASE: Base = if cfg!(windows) {
    ("APPDATA", "blik")
} else {
    ("HOME", ".config/blik")
};
const STATE_BASE: Base = if cfg!(windows) {
    ("LOCALAPPDATA", "blik/state")
} else {
    ("HOME", ".local/state/blik")
};

fn resolve(own_var: &str, xdg_var: &str, (parent_var, tail): Base) -> Option<PathBuf> {
    resolve_from(
        std::env::var_os(own_var).as_deref(),
        std::env::var_os(xdg_var).as_deref(),
        std::env::var_os(parent_var).as_deref(),
        tail,
    )
}

/// Config dir: `BLIK_CONFIG_HOME` > `XDG_CONFIG_HOME`/blik > `~/.config/blik` (Windows: `%APPDATA%/blik`).
pub fn config_dir() -> Option<PathBuf> {
    resolve("BLIK_CONFIG_HOME", "XDG_CONFIG_HOME", CONFIG_BASE)
}

/// State dir (the upgrade marker lives here - state, not config/data): `BLIK_STATE_HOME` >
/// `XDG_STATE_HOME`/blik > `~/.local/state/blik` (Windows: `%LOCALAPPDATA%/blik/state`).
pub fn state_dir() -> Option<PathBuf> {
    resolve("BLIK_STATE_HOME", "XDG_STATE_HOME", STATE_BASE)
}

/// The user config file: `<config_dir>/config.toml`.
pub fn config_file() -> Option<PathBuf> {
    Some(config_dir()?.join("config.toml"))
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
    pub(crate) fn table(text: &str) -> toml::Table {
        toml::from_str(text).expect("test toml")
    }

    /// The template with every setting on: each `# ` line without its two characters, `##` prose
    /// dropped (standard rule 32).
    pub(crate) fn all_on(template: &str) -> String {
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

    pub(crate) fn scratch(name: &str) -> crate::testutil::Scratch {
        crate::testutil::Scratch::new("cfgtest", name)
    }
}
