# 0457 - ui-shots: both UIs' tile controls under the pointer, for the /design round

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-396 (blik's own tile controls chosen; polished in /design rounds), T-475
- **Done when:** `python -I scripts/ui-shots.py tile-controls-blik tile-controls-uosc` takes
  four shots (1280x720 and 3440x1440) with tile 1's row and line shown under the pointer, in
  bench_kit's headless sway, never the owner's screen.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The first /design round for blik's tile controls (T-475) starts from how both UIs look today,
at the sizes the owner uses. ui-shots.py had no pointer, and a tile's controls only show under
one, so none of its shots showed them. It now has the kit's virtual pointer and two shots: a
two-tile window on the S22 testsrc2 clips, the pointer resting on tile 1's line 10 px above
its bottom, once with `tile_ui = "blik"` (blik's row, its 4 pt line, the volume line and the
time plate) and once with `"uosc"` (blik's row moved left for uosc's column, uosc's 40 px
timeline with its elapsed and remaining times). The same window profile appends uosc in both,
so only `tile_ui` differs. At 3440x1440 blik's line is close to invisible, which is the owner's
H-183 point, now on a picture.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A control's state, not a new line:** blik prints a row line when the row changes, not
  every frame. A window that opens under a resting pointer shows its row at once, so the
  hover's own moves print nothing new. The shot reads the latest of the row line and its hide
  line instead: whichever came last is the row's state. The first run missed exactly this.

## Key files walked
- `scripts/ui-shots.py` - `window_rect`, `tile_rects`, `hover`, the two shots in `shots`,
  `take`'s pointer.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 30 window frames after the row shows cover uosc's fade-in (its animation is
  100 ms; 30 frames are 0.5 s at 60 Hz). **Would break if:** a slow rig draws under 30 fps;
  the uosc shot would catch it mid-fade. **DESIGN bet:** none (a tool).

## How to verify
`python -I scripts/ui-shots.py tile-controls-blik tile-controls-uosc` prints four `ok` lines
and writes bench/scratch/ui-shots/{1280x720,3440x1440}/tile-controls-{blik,uosc}.png.
