# vendor/eframe - blik note

This is crates.io `eframe 0.36.1` with egui PR #8398 applied to `src/native/run.rs` (the only changed
file): it removes the `ControlFlow::Poll` in `check_redraw_requests` and always sets an explicit
`WaitUntil`/`Wait`, so a native-Wayland window does not busy-spin a core when occluded or on an immediate
repaint. See `UNDA-PATCH.md` (carried over) for the exact diff and provenance.

- Copied 2026-08-26 from `~/playground/claude/music_player/vendor/eframe` (already patched there).
- License: `MIT OR Apache-2.0` (eframe's license). The verbatim texts are vendored alongside as `LICENSE-MIT`
  (with egui's copyright) and `LICENSE-APACHE`.
- Used by the blik GUI (crates/blik) AND the S1 egui spike (spikes/gui_hotpath/egui) via a `[patch.crates-io]
  eframe = vendor/eframe` (the app's patch is in the workspace-root Cargo.toml; the spike has its own).
  COMMITTED in-tree so a fresh clone builds the GUI with no manual restore.
- REMOVE this vendored copy + the two `[patch.crates-io]` entries when a released eframe carries PR #8398
  (DESIGN O-7), then switch to the crates.io eframe (rewriting the app's `ui()` to upstream `update()`) and
  re-run the S1 occluded-CPU measurement.
