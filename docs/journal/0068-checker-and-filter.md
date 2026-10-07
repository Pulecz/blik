# 0068 - A checkerboard behind transparency; `n` for sharp pixels

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-082 (filter), D-083 (checkerboard); T-010, T-013
- **Done when:** transparent parts show a checkerboard in viewer and grid (`[view]
  transparency = "background"` turns it off); `n` cycles auto / nearest / linear and auto
  shows real pixels above 200 %; unit tests; the owner checks both in H-20.

> Plain English for an owner who does not read Rust fluently.

## What + why
Two table stakes from the v0.8 list (D-024).

**Checkerboard (T-010).** A PNG with a transparent background used to sit on the plain
background colour, so you could not tell "transparent" from "dark grey". Now a grey
checkerboard is painted under every picture, in the viewer and in grid cells. An opaque
photo covers it completely, so only transparent parts show it. It is one small 16 x 16
texture repeated over the picture's rectangle, turned with the view rotation, and costs
nothing measurable. `[view] transparency = "background"` brings back the plain look.

**Filter (T-013).** When the GPU draws a picture bigger than its pixels, it blends
neighbouring pixels (linear filtering). That is smooth at normal sizes but hides the real
pixels when you zoom in to check focus. In the default "auto" mode, blik now switches to
nearest-pixel above 200 % on screen (counted in device pixels), so each image pixel
becomes a sharp square. `n` cycles auto -> nearest -> linear, and the status line names the
mode. A change re-uploads the current picture once from the cached decode; nothing is
decoded again.

## Concepts explained
- **Texture filter.** The rule the GPU uses to colour a screen pixel that falls between
  image pixels: blend the neighbours (linear) or take the nearest one (nearest). egui sets
  it per texture, so a switch means a new texture.
- **UV past 1.0.** Texture coordinates beyond the image edge repeat it when the texture
  asks for wrapping - that is how one tile covers any size.

## Key files walked
- `crates/blik/src/main.rs` - `Filter`, `checker_image`, the upload block (filter option,
  re-upload on a change), `draw_image_quad` (new `uv_max`); `crates/blik/src/grid.rs` -
  `draw_cell` paints the tile under thumbnails.
- `crates/blik-core/src/config.rs` - `section_choice`, `[view] transparency`;
  `crates/blik-core/src/input.rs` - `Command::ToggleFilter` (`n`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one re-upload when crossing 200 % is not felt (a 6 MP texture, ~20-40 ms
  once). **Would break if:** the owner notices a hitch while zooming - a second texture
  could be kept instead.

## How to verify
- `make test` (main.rs `filter_auto_is_smooth_up_to_200_percent_and_the_checker_tile_
  alternates`, config.rs `view_transparency_is_checker_unless_background`).
- Owner (H-20, 2026-10-07): checkerboard in viewer and grid, sharp pixels when zoomed,
  `n` cycles - confirmed.
