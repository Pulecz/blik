# 0020 - v0.4 viewer polish + cull safety

- Date: 2026-08-28
- Commits: 18f39ef (zoom-to-cursor), d4a5c51 (cull arm-lock), 5547a9a (sort), e49bc6a
  (slideshow), 2151bbc (frame-step), 5beade0 (info overlay)
- DESIGN refs: sec 5 (viewer, cull), O-1 (keymap), O-12 (cull)

## What + why
Six small, self-contained improvements to the single-image VIEWER and to cull ergonomics,
each its own slice. They came from the owner using v0.3: zoom that follows the cursor, a
safety so the cull digit keys cannot fire by accident, folder sort options, a slideshow,
mpv-style frame stepping for gifs, and a richer, configurable info overlay. None needed a
new subsystem - they build on the view math, the animation clock, the keymap, and the config
loader already in place. (The bigger XnViewMP-style tree panel the owner also wants is being
taken separately as a throwaway spike, since it is a whole new UI architecture.)

## Concepts explained (Rust / GPU / config)
- Zoom-to-cursor: `pan` is a screen-pixel offset of the image center from the viewport
  center. To keep the pixel under the mouse fixed while the scale goes from `s` to `s'`, pan
  must absorb the change: `pan' = anchor*(1 - s'/s) + pan*(s'/s)`, where `anchor` is the
  cursor's offset from the viewport center. The ratio comes from the ACTUAL zoom change so
  hitting the clamp does not drift.
- The arm-lock is a boolean gate, not a new mode: you stay in the viewer/grid, and a check
  in the one place the digit keys act (`execute`) turns them into a no-op until armed. The
  command lives in blik-core (a TUI could reuse it); the armed state + gate live on the egui
  App.
- The slideshow reuses the reactive repaint: while on, it calls
  `request_repaint_after(interval)`; while off it schedules nothing, so idle CPU stays ~0.
  Same for gifs - a still image never asks for a repaint.
- Frame stepping is just pinning the animation clock: `Frames::start_ms_of_frame(k)` is the
  cumulative delay to a frame's start, and setting the paused offset to it makes `frame_at`
  return exactly that frame.
- mtime is formatted to a civil date with Howard Hinnant's days->y/m/d algorithm (about ten
  lines) rather than pulling in a date crate.

## Key files walked
- crates/blik-core/src/view.rs - `ViewState::zoom_at` - the cursor-anchored zoom
  (unit-tested).
- crates/blik-core/src/scan.rs - `SortKey` + `sort_paths` - name (no stat) / mtime / size
  (stat), reversible.
- crates/blik-core/src/lib.rs - `Frames::start_ms_of_frame` - the frame-step clock helper.
- crates/blik-core/src/config.rs - `[cull] arm_on_start`, `[view]
  sort`/`sort_reverse`/`slideshow_secs`, `[info] fields` (+ `InfoField`); all defaulted,
  warned-on-bad, documented in default-config.toml.
- crates/blik-core/src/input.rs - `ToggleCullArm`, `ToggleSlideshow`,
  `FramePrev`/`FrameNext` commands + the `c` / `s` / `,` / `.` default binds (viewer + grid
  where sensible).
- crates/blik/src/main.rs - `cull_gate`, the slideshow tick, `frame_step`, the field-driven
  `i` overlay, and App::new refactored to take `LoadedConfig` (was growing past clippy's arg
  limit).

## Assumptions + risks (the postmortem ledger)
- Assumed: locking the cull digits by DEFAULT is the safer choice, worth the extra `c` press
  to arm. Would break if: the owner finds arming friction on a heavy culling day. DESIGN
  bet: `[cull] arm_on_start = true` restores the instant flow; the badge + "cull locked"
  status keep it discoverable.
- Assumed: name sort staying stat-free is the right default. Would break if: a user expects
  mtime order out of the box. DESIGN bet: mtime/size stat every file (the R-3 stat-storm
  cost on a NAS), so they are opt-in and the config says why.
- Assumed: the slideshow tick advancing the shared cursor (mode-agnostic) is fine. Would
  break if: someone wants the grid to keep a still view while the viewer runs a slideshow.
  DESIGN bet: one cursor is simpler; revisit if it bites.
- Assumed: formatting mtime as UTC is acceptable. Would break if: a user expects local time.
  DESIGN bet: no timezone dependency for now; the label says UTC. Local-time formatting is a
  later nicety.
- Assumed: a field with no value (rotation at 0, frame on a still) rendering nothing is the
  right behavior for a configurable overlay. Would break if: a user wants a placeholder
  line. DESIGN bet: silence is cleaner; the field list is theirs to set.

## How to verify
- `make test` (51 blik-core tests at the time; the bin crate had none until 0021), `cargo
  clippy --all-targets`, `cargo fmt --all -- --check`, `make ascii-check` all green.
- GUI (confirmed 2026-08-28, fullscreen): scroll-zoom holds the pixel under the cursor; `i`
  shows the configured fields incl. size + a live "frame X/N" on a gif; `,`/`.` step frames
  (counter + "paused"); `1` while locked is a no-op with "cull locked - press c to arm"; `c`
  shows CULL ARMED; `s` runs the slideshow (SLIDESHOW badge). Sort + zoom math are
  unit-tested.

## Open questions
- The folder tree side panel + runtime "set target" (DESIGN :132/:447) remain deferred to
  v0.5, gated on a tree-panel SPIKE (a new SidePanel/context-menu UI + subdir scan +
  LocationSource). See the next spike.
