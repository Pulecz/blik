# 0573 - fewer tiles at a time

- **Date:** 2026-12-27
- **Commits:** the commit of T-604, on the branch `next`
- **Tier:** 2
- **Tasks:** T-604, T-605
- **Decisions:** D-497 (DESIGN 56.1)
- **Done when:** T-604's line; the owner looks at it with 0.8.0's package

## What + why
With twelve tiles open each is small. alt+PageUp, alt and the wheel, or a button of the bar show the first 8, 6, 4, 3 or 2 of
them; the other way leads back to all. The rest are paused and muted meanwhile, with their own state kept. The fourth layout,
`mosaic`, puts the tiles side by side at their own shapes; with twelve of mixed shapes they cover 97 % of the window.

The same day the version went to 0.8.0 on `next`, for one Arch package on the owner's PC: no tag, nothing public (D-496). The
packages for other systems keep 0.7.0's recipes until a public release raises them (D-458).

The owner installed `0.8.0-1` and ran h195 the same night, one run: the bar came at its edge and went again, the zoom, `mosaic`
with six tiles, the bar at the top; and three answers, all yes: the bar stays away while the mouse moves over the videos, the
videos have their line, a comic's slideshow has its two ("all good with the h195", H-207).

The suites on the package missed twice, both in the tests: a refused layout name was `mosaic`, which is a layout now, and one
part asked sway for a window size a single time. sway takes a late picture in the old size as the new size (journals 0497,
0520), so one request can come to nothing when two rigs load the box. `resized` in video-test asks until the size holds, at all
six places.

## Concepts explained
- **One place that settles a state:** who is held depended on a fill, a focus that moved under it and a tile that closed, each
  with its own calls. The zoom would have doubled them. `settle` compares every tile with what it should be, in every frame,
  and the calls are gone. A tile that opens late or a video a controller loads into a hidden tile is caught the same way.
- **A cache by its question:** `mosaic` takes some 10 ms for twelve tiles. Its last question (the area and the shapes) is kept
  beside its answer, and only another question is worked out.

## Key files walked
- `crates/blik/src/video_tiles.rs` - `zoom_step`, `settle`, `on_screen` - the zoom and who is held.
- `crates/blik/src/video_tiles/tiles_frame.rs` - `lay_out` - the first k tiles, the shapes, the cache.
- `crates/blik/src/video_tiles/tiles_mouse.rs` - `zoom_wheel` - the turn is taken out of the frame before a tile reads it.
- `crates/blik-core/src/mosaic.rs` - the arithmetic (journal 0570).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** tiles in `mosaic` keep their shapes for a while. **Would break if:** a slideshow of mixed pictures runs in a view
  tile: at each picture of another shape every tile gets a new place. **DESIGN bet:** 56.1.
- **Assumed:** a paused core costs next to nothing. **Would break if:** 99 tiles are open: each core keeps its memory and its
  open files while hidden (D-393's limit counts them all).

## How to verify
`PARTS=tilezoom,tiles,tilebar python -I scripts/video-test.py`

## GUI KB feedback
A state that several events change (a fill, a focus, a close) is settled in one place in every frame, by comparing what is with
what should be; calls at each event miss the one that comes later.
