# 0003 - S1 egui path + provisional D-005 verdict

- Date: 2026-08-26
- Commits / spikes: this commit; spikes/gui_hotpath/egui/, vendor/eframe/
- DESIGN refs: D-005 (+ verdict), section 6 (S1), decision log, O-7

## What + why
Built the egui/eframe (wgpu) S1 path and measured it head-to-head with softbuffer, to decide
D-005 (the display toolkit). egui uploads the image to a GPU texture once and zooms/pans by
transforming a quad, so zoom is ~free regardless of image size - the opposite of the CPU
path, which re-scales from full-res each step. Measured on the dev sway session: egui zoom
0.088ms (8MP) / 0.145ms (16MP) flat, idle 0% and occluded 0%, RSS ~189MB. Provisional
verdict: egui primary, softbuffer the `--no-gpu` fallback. The raw winit+wgpu path was not
built - egui is already wgpu-backed (its numbers are the GPU numbers) and it gives blik the
UI chrome (grid, dialogs, config, overlay) a raw-wgpu app would have to hand-build.

## Concepts explained
- GPU texture + transform: the decoded pixels are uploaded to the graphics card ONCE.
  Zooming just tells the GPU to draw that texture bigger/at an offset - no CPU pixel work
  per zoom. That is why egui's per-zoom cost (~0.1ms) does not grow with image size, while
  the CPU path's (9-19ms) does.
- Vendored eframe: a released eframe 0.36.1 busy-spins a core on Wayland when the window is
  occluded (a known bug). We copied music_player's already-patched eframe (PR #8398) so blik
  measures idle/occluded at ~0%. This is a temporary vendoring - delete it when a release
  carries the fix (O-7).
- eframe re-exports egui as `eframe::egui`; using a SEPARATE `egui` dependency can pull in a
  second egui crate whose types do not match eframe's. The fix is to use only
  `eframe::egui`.

## Key files walked
- spikes/gui_hotpath/egui/src/main.rs - `App::ui` (this vendored eframe fork uses `ui(&mut
  Ui,..)`, not the standard `update`): loads the texture once, draws it under a zoom+pan
  transform, `--bench N` steps the zoom and reports per-frame CPU-build time.
- spikes/gui_hotpath/egui/Cargo.toml - eframe (patched via `[patch.crates-io]` ->
  ../../../vendor/eframe), no separate egui dep, own `[workspace]`, dev deps at opt-level 2.
- vendor/eframe/ (33 files, eframe 0.36.1 + PR #8398) + BLIK-NOTE.md provenance.
- spikes/gui_hotpath/RESULTS.md (three-row table + verdict), DESIGN D-005 verdict + decision
  log.

## Assumptions + risks (the postmortem ledger)
- Assumed: egui's ~0.1ms/frame + ~189MB RSS is an acceptable price for GPU-smooth zoom +
  free UI chrome. Would break if: the owner's target is very low-memory or they dislike
  egui's look/feel. DESIGN bet: D-005 verdict is PROVISIONAL - owner re-confirms; softbuffer
  stays as the lighter fallback.
- Assumed: not building raw winit+wgpu is fine because egui is wgpu-backed and supplies UI
  chrome. Would break if: egui's per-frame overhead matters at 4K/high-Hz on the real app.
  DESIGN bet: revisit only if a real bottleneck appears; the spike can be built then.
- Assumed: borrowing music_player's eframe fork (App::ui) does not distort the GPU numbers.
  Would break if: its wrapper changed rendering - it does not (it only wraps a
  CentralPanel). blik's real app should vendor a CLEAN eframe (standard update()); noted in
  RESULTS.

## How to verify
- `cargo build --release --manifest-path spikes/gui_hotpath/egui/Cargo.toml` green.
- On sway: `BIN --bench 30 IMG` prints `BENCH egui update_ms ~0.1`; `measure.sh` idle + `-o`
  occluded both ~0% (occluded 0% confirms the vendored patch). `make ascii-check` clean;
  `make check` (app workspace) unaffected by vendor/eframe (excluded).

## Open questions
- Owner confirmation of the D-005 verdict + optional raw winit+wgpu data point.
- S1 Phase 2: virtualized thumbnail grid on egui (the organizer view), reusing the S2 decode
  path.
