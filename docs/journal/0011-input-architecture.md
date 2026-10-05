# 0011 - input architecture: command indirection + TOML keymap (O-1)

- Date: 2026-08-27
- Commits: 9012514 (core input+config), 1c29f15 (bin rewiring); this (docs)
- DESIGN refs: O-1; sections 4, 5; risk R-1

## What + why
Realized the O-1 input architecture so keys are DATA, not hardcoded behavior - and so v0.2's
cull keys route through one registry from day one instead of being rewired later. Keys map
to named `Command`s through a per-`Mode` `Keymap`; the front-end translates its own key
events into a toolkit-agnostic `KeyChord`, looks up the command, and runs it.

- blik-core (toolkit-agnostic, R-1/D-006 - a future TUI reuses it):
  - input.rs: `Command` (Next/Prev/First/Last/Zoom/Fit/Pan/Quit) + FromStr; `Key` + `Mods` +
    `KeyChord` with a string grammar ("l", "ctrl+p", "shift+right", "plus"); `Mode` (Viewer
    wired); `Keymap` with discoverable defaults (arrows/hjkl/Home-End/+-/f/q) +
    `apply_table` for overrides ("none" unbinds).
  - config.rs: load `[keys.viewer]` from `${XDG_CONFIG_HOME:-~/.config}/blik/config.toml`
    (or --config PATH). A missing default file is silent; a broken file yields warnings +
    defaults, NEVER an error (a viewer must open).
- blik (egui bin): `to_core_key` / `to_core_mods` translate egui events -> KeyChord;
  `App::execute(Command)` dispatches. Also single-file arg (`blik pic.jpg` opens its folder
  positioned at that file) + `--config`.

## Concepts explained
- Command indirection: a key does not call a function directly - it names a Command, and one
  dispatch runs it. So rebinding is editing data (TOML), and a later command palette /
  scripting hook all target the same vocabulary. This is the seam vimiv/imv use; blik builds
  it before the command set grows.
- Why the keymap lives in core, not the egui bin: the same commands + config must serve a
  future TUI (D-006). Only the egui-key -> KeyChord translation is toolkit-specific and
  stays in the bin.

## Verified
- Unit tests (blik-core): Command round-trip, chord parse (mods + "plus"), default lookup,
  override + unbind.
- Live (grim + wtype, color-asserted screenshots): single-file arg opens AT the file; h=prev
  / l=next via the keymap; a config `space = "prev"` flips space to prev; a bad command
  prints `unknown command '...'` on stderr and the viewer still opens.

## Assumptions + risks
- Assumed: single-key chords + modifiers cover v0.1.x. Multi-key sequences (gg, counts) +
  which-key are the next input layer; the KeyChord/Keymap types leave room but the trie is
  not built.
- Assumed: egui reports ctrl/alt/shift reliably; it does NOT expose the Linux Super key, so
  `super_` is always false from the egui front-end (a binding needing Super would not fire -
  none are in the defaults).
- `repeat: false` means holding a key does not auto-repeat the command (one press = one
  action); revisit if hold-to-pan/zoom is wanted.

## How to verify
- `cargo test --workspace`; `blik <file.jpg>` opens at the file; arrows AND hjkl navigate,
  +/- zoom, f fit, q quit. Drop a `~/.config/blik/config.toml` with a `[keys.viewer]` table
  to rebind; a bad line warns on stderr and is skipped.

## Open questions
- The deferred input layers (which-key, chord trie + count prefixes, the ':' / Ctrl+P
  palette, vim/mc/emacs presets) land when the command set is larger. Grid/Command modes
  arrive with v0.3.
