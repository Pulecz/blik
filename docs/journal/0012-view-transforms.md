# 0012 - v0.1.x Phase A: view rotate + fixed-scale modes

- Date: 2026-08-27
- Commits: 7c65eb0 (core), 804a04a (bin); this (docs)
- DESIGN refs: section 5; D-010; O-1

## What + why
First v0.1.x phase: interactive view rotate + fixed-scale modes, both as view state + new
Commands routed through the O-1 keymap. View-only (write-back rotate is v0.4).

- blik-core/view.rs: `ScaleMode { Fit, Fill, Actual, Width, Height }` + `base_scale()`;
  `ViewState` gains `mode` + `rotation_quarters` (0..3, ON TOP of the EXIF orientation baked
  into the pixels) + `set_mode` / `rotate_cw` / `rotate_ccw` / `rotation_swaps_axes`.
  `reset()` clears all of it.
- blik-core/input.rs: Commands scale_fit/fill/actual/width/height + rotate_cw/rotate_ccw.
  Default keys: r / shift+r rotate; 0 = fit-mode, 1 = actual (1:1), 2 = fill, 3 = width, 4 =
  height; f still = full reset.
- blik bin: the draw path swaps `painter.image` for a textured `egui::Mesh` whose quad is
  rotated by rotation_quarters*90 about center+pan; the base scale uses rotation-swapped
  dims so a rotated image fits.

## Concepts explained
- EXIF orientation vs view rotation: EXIF is baked into the decoded pixels (so images open
  upright); view rotation is a live transform the user applies on top, and it costs nothing
  (the texture is uploaded once, the quad is just rotated - D-010). They compose.
- Scale mode vs zoom: the mode sets a BASE scale (fit / fill / 1:1 / width / height); zoom
  multiplies it. Switching mode resets zoom to 1.0 so the mode is exact; f resets
  everything.

## Verified
- Unit tests: base_scale for all five modes; rotation wrap + axis-swap.
- Live (grim + wtype): a gradient rotated 90 CW shows the expected rotated gradient; a
  scale-mode key renders without crashing; single-file arg opens the right file at start
  index 0.

## Assumptions + risks
- Rotation is 90-degree steps only (the mesh supports arbitrary angles later). Free-angle +
  a crop tool are v0.4 structural-edit territory.
- Large images at Actual (1:1) can exceed the window; pan handles it. Scaled-decode (O-8) is
  still the answer for 4K/8K memory, deferred.

## How to verify
- `cargo test --workspace`; `blik <img>`, then r / shift+r rotate, 1/2/3/4 scale modes, f
  reset.

## Open questions
- None new. Next: Phase B (static S3-lite formats - SVG default + HEIF/AVIF behind an
  optional feature).
