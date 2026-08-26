# 0002 - S1 GUI hot-path: softbuffer path + measurement rig

- Date: 2026-08-26
- Commits / spikes: this commit; spikes/gui_hotpath/
- DESIGN refs: D-5 (GUI stack), D-5a/b, section 6 (S1)

## What + why
Start of spike S1, which decides D-5 (the display toolkit). S1 measures three paths on the same
single-image hot-path: a CPU softbuffer baseline, winit+wgpu, and egui. This commit lands the FIRST path
(softbuffer - also blik's `--no-gpu` fallback) plus the shared measurement rig; winit_wgpu and egui are
next. The decisive numbers come from the owner's sway session (a GUI window is interactive, so the owner
runs it, per CLAUDE.md); Claude's job is to get each path compiling and provide the exact commands.

## Concepts explained
- Software rendering (softbuffer): the app writes pixels into a plain shared-memory buffer and asks the
  Wayland compositor to show it - no GPU. blik uploads the decoded image, scales it on the CPU to the
  window size, and copies it in. This is the fallback path and the baseline the GPU paths are compared to.
- Reactive repaint: the viewer only asks to redraw when something changes (a key press). At rest it draws
  zero frames, so idle CPU is ~0%. `--pace free` overrides this to draw continuously (with a small zoom
  wobble so the CPU scaling runs each frame) - that is how we measure sustained frame cost.
- The measurement method (measure.sh, adapted from music_player): CPU% of one core is (delta of
  utime+stime from /proc/PID/stat) / clock-ticks / seconds * 100; fps is counted from the `DIAG fps=`
  lines the app prints once per second on stderr; focus is asserted with swaymsg (and `-o` parks the
  window on a hidden workspace to measure the occluded case). No perf, no external profiler.

## Key files walked
- spikes/gui_hotpath/softbuffer/src/main.rs - `App` (winit 0.30 ApplicationHandler) + `render()` (CPU
  scale + blit into the softbuffer buffer) + `load_upright()` (decode + bake EXIF orientation).
- spikes/gui_hotpath/measure.sh - the /proc sampler + DIAG-fps counter + swaymsg focus/occlude.
- spikes/gui_hotpath/RUN.md, RESULTS.md - commands/budgets and the (PENDING) results table.

## Assumptions + risks (the postmortem ledger)
- Assumed: winit 0.30 + softbuffer 0.4 + `image` 0.25 compile and open a window on the owner's sway.
  Would break if: an API/version mismatch on the owner's machine. DESIGN bet: pinned to the sibling
  projects' known-good majors; compiles here (release, 45s).
- Assumed: v1 CPU scaling via `image::imageops::resize` (Nearest) is representative enough for a first
  measurement. Would break if: it is so slow it misrepresents the CPU path. DESIGN bet: it is the floor;
  the production CPU path uses fast_image_resize (SIMD) - swap in if the path looks worth it (RESULTS.md).
- Assumed: measure.sh's single-PID sampling matches the app (the binary does not fork). Would break if:
  run via `cargo run` (a parent process) - RUN.md says run the release binary directly.
- Assumed: the `DIAG fps=` stderr line + `BlikSoftbuffer` app_id are what the rig keys on. Verified in code.

## How to verify
- `cargo build --release --manifest-path spikes/gui_hotpath/softbuffer/Cargo.toml` is green.
- On sway: `spikes/gui_hotpath/RUN.md` commands produce a `RESULT cpu=.. fps=..` line; idle ~0%, occluded
  ~0%, `--pace free` shows sustained fps. `make ascii-check` clean.

## Open questions
- winit_wgpu + egui paths still to build (egui needs the vendored eframe 0.36.1 + PR #8398 - copy
  music_player/vendor/eframe). Then fill RESULTS.md and resolve D-5.
- Is raw winit+wgpu worth its boilerplate over egui (which is already wgpu-backed and measured cheap)?
