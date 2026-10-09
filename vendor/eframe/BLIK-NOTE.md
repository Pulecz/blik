# vendor/eframe - blik note

This is crates.io `eframe 0.36.1` with two changes. Change 1 is egui PR #8398 applied to
`src/native/run.rs`: it removes the `ControlFlow::Poll` in `check_redraw_requests` and always sets an explicit
`WaitUntil`/`Wait`, so a native-Wayland window does not busy-spin a core when occluded or on an immediate
repaint. See `UNDA-PATCH.md` (carried over) for the exact diff and provenance.

Change 2 (blik journal 0104, O-13, 2026-10-09) is the `--verbose` start timers:
- `set_start_stamps(t0)` (`src/native/mod.rs`, re-exported in `src/lib.rs`);
- six `start_stamp` calls: `event_loop` (`run.rs` `run_wgpu`), then `window`, `wgpu_instance`,
  `wgpu_device`, `integration` and `egui_winit` (`wgpu_integration.rs`).

Nothing prints unless the app calls `set_start_stamps`. Diagnostic only; it goes with this copy at
O-7. If the 55 ms question is still open then, re-add the stamps as blik-side timing around a
crates.io eframe.

- Copied 2026-08-26 from `~/playground/claude/music_player/vendor/eframe` (already patched there).
- License: `MIT OR Apache-2.0` (eframe's license). The verbatim texts are vendored alongside as `LICENSE-MIT`
  (with egui's copyright) and `LICENSE-APACHE`.
- Used by the blik GUI (crates/blik) AND the S1 egui spike (spikes/gui_hotpath/egui) via a `[patch.crates-io]
  eframe = vendor/eframe` (the app's patch is in the workspace-root Cargo.toml; the spike has its own).
  COMMITTED in-tree so a fresh clone builds the GUI with no manual restore.
- REMOVE this vendored copy + the two `[patch.crates-io]` entries when a released eframe carries PR #8398
  (DESIGN O-7), then switch to the crates.io eframe (rewriting the app's `ui()` to upstream `update()`) and
  re-run the S1 occluded-CPU measurement.
