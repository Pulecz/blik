# 0165 - T-115: strips over 8192 px drawn in tiles

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-178 (the variant, from S21); D-176 (the knob); DESIGN 20
- **Done when** (agreed 2026-10-16, "Ok let's do T-115"): unit tests for the tile cut and the
  tiles in view; `just strip-test` shows the 1600 x 12360 strip at full height with every
  key and wheel check passing; a headless seam capture against one texture within 2 levels;
  a scroll over a 1600 x 32000 strip late on at most 1 % of frames; the owner's package test

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now a strip taller than the graphics card's 8192 px limit was shrunk to fit it, a blur
at the window's width. Now blik cuts it into tiles of 4096 rows, each its own texture, and
draws them one under the other. Your 1600 x 12360 test strip shows at its full 12360 rows
(4 tiles); a 1600 x 32000 one in 8.

Only the tiles on screen, plus one above and one below, are on the card; the others are
freed as you scroll. The picture's decoded pixels stay in blik's read-ahead memory, which
keeps the picture you look at even when it is bigger than the memory budget.

## What the headless test found on the way
- **The "full size" request clamped strips.** When the view needs more pixels than the
  first copy has, blik decodes the picture again at full size. That request still shrank
  everything to 8192, so a strip came back as one 410 x 8192 texture. A strip now stays
  whole there too (`Limits::wanted`, unit-tested).
- **Same picture, different triangles.** A rectangle is drawn as two triangles. The tiles
  first used egui's own rectangle, whose diagonal runs the other way; the card then rounds
  its texture lookups slightly differently, and a few sharp edges differed by up to 17
  levels. Drawn with the same two triangles as the one-texture picture, one tile over the
  whole picture matches it exactly.
- **blik's sharp-pixel filter.** Above 2x magnification blik shows sharp pixels instead of
  smoothing (key `n`). With sharp pixels a tiny difference picks the neighbouring row, so the
  seam check switches to smooth (`n` twice), where a seam would show if there were one.
  Result: within 2 levels.
- **The copy on the window's thread.** Turning a tile's 26 MB of pixels into egui's image
  takes about 4 ms. Done between two frames at 175 Hz, it made 6 of 640 scroll frames late
  (the bar is 1 %). The tile coming next is now prepared on a worker thread: 0 late of 642
  and of 643 in two runs.

## Concepts explained
- **UV:** the part of a texture a rectangle shows, from 0 to 1. Each tile also holds one row
  of each neighbour, and its UV starts one row in, so the smoothing at a tile's edge blends
  with the real next row instead of repeating its own last row (S21: 5 levels off without).
- **A worker thread:** a second line of work in the same program. It builds the next tile's
  image and wakes the window when it is ready; the window only hands it to the card.

## Key files walked
- `crates/blik-core/src/view.rs` - `TileRows`, `strip_tiles`, `tiles_near` and their tests.
- `crates/blik-core/src/prefetch.rs` - `Limits::wanted`: strips at full height, in the
  full-size request too.
- `crates/blik/src/main.rs` - `StripTiles`, `strip_tile_rows`, `draw_strip_tiles`,
  `tile_image`, `note_strip_frames`, the knob `tile_rows_knob`.
- `scripts/strip-test.py` - 27 checks: the keys and wheel, b-strip in 4 tiles, the 32000
  scroll (`run_tall`), the seam (`run_seam`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the decoded strip fits in memory: 1600 x 65000 is 397 MB, held while it is
  shown. **Would break if:** a strip is much taller; the decoder's own limit refuses it
  before blik does (an error on the canvas, not a crash).
- **Assumed:** the first copy decoded at the window's first size is replaced soon. In the
  headless rig the first frame reports the window's initial 1280 width, so the 32000 strip
  is decoded twice (1280 wide, then 1600). **Would break if:** the second decode is slow on
  a slow box; the owner's test watches for it.
- **Assumed:** a rotated strip is rare: it falls back to one shrunk texture.
- **Assumed:** the rig's 175 Hz and RX 9070 carry over. **Would break if:** the Toshiba's
  integrated GPU uploads a tile much slower (H-73 counts late frames on real strips).

## How to verify
`just bench-build`, `just bench-build-knobs`, then `just strip-test` (27 checks); `just
test` for the unit tests.

## GUI KB feedback
A lesson for `lessons/images-and-video.md` (images and video). The KB's hook refused the commit
on 2026-10-16 while its `standard_handoff.md` was pending, so it comes this way.
- **Directive:** a picture over the texture limit is tiled with one overlap row per side;
  each tile is drawn with the same two triangles (corner order and diagonal) as the code that
  draws the whole picture; seams are tested under the linear filter, never nearest.
- **Applies:** egui, wgpu. **Seen on:** epaint 0.36.1, egui-wgpu 0.36.1, wgpu 30.0.1 (blik's
  lock at a98e469). **Caught by:** a headless pixel compare, tiled screen against a
  one-texture screen.
- **Battlefield (blik, fixed a98e469):** the first compare differed by up to 17 levels on
  isolated pixels. Switching `Painter::image` to `Mesh::add_rect_with_uv` changed no number,
  since both split the quad along the other diagonal from blik's `[0, 1, 2, 0, 2, 3]` quad.
  Matching the corner order made one tile over the whole strip pixel-identical. The 3-24
  level residue with 256-row tiles was blik's auto filter (nearest above 2x, the rig at
  2.15x) picking the neighbouring row. Under linear: within 2 levels. About 15 minutes of
  rebuilds and headless runs.

## Owner test (H-73, 2026-10-16, package 0.6.42-1)
h73: version ok; strip-test 27/27 against the installed blik. On the owner's own strips (up to
55425 px tall): 11 opened, all 11 in tiles, 55 tile uploads (the slowest 5.6 ms), 5383 scroll
frames with 22 late (0.4 %, under the 1 % bar). "Tall strips were sharp, fitted to the width,
smooth to scroll"; keys "that worked the same"; no line where tiles meet (the owner read the
question as pages; a strip of 55425 rows has 13 tile seams, none visible). Tagged v0.6.42 on
6b5fccd.
