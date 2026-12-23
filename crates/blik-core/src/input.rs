//! The command-indirection input architecture (DESIGN O-1). Keys map to named `Command`s through a
//! per-`Mode` `Keymap`; a front-end translates its own key events into a toolkit-agnostic `KeyChord`, looks
//! up the command, and executes it. This lives in blik-core (not the egui bin) so a future TUI front-end
//! reuses the same commands + config (R-1, D-006).
//!
//! Scope: single-key chords with modifiers, two wired modes (Viewer + Grid, v0.3), TOML override. Deferred
//! (the types leave room): multi-key chord sequences + count prefixes, which-key, the command palette,
//! presets, and the Command (palette) mode.
//!
//! `command` holds what can be done, `key` how a key press is written, `keymap` which key does what.

mod command;
mod key;
mod keymap;

#[cfg(test)]
pub(crate) use command::tests::every_command;
pub use command::{Command, OrderPick, ThemePick};
pub use key::{Key, KeyChord, Mods};
pub use keymap::{
    picture_click, video_click_pauses, video_pointer, KeyProfile, Keymap, Mode, MouseButton,
    MPV_VIDEO_KEYS,
};
