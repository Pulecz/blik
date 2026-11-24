# 0402 - clipsync's "frame 1 on the way back" was the check's own read (T-359)

- **Date:** 2026-11-24
- **Commits:** `4cac404` (the check), `b541840` (its notes as `NOTE ` lines)
- **Tier:** 1 (a test's read corrected; no blik code)
- **Decisions:** none (D-296's barrier and h129's check stand)
- **Done when:** the stray frame's cause placed (blik's return path, the tile's core or the
  check's own read); a fix or the check corrected with its reason; `PARTS=clipsync` passes twice
  on both boxes

> Plain English for an owner who does not read Rust fluently.

## What + why
video-test's clipsync part checks the clip compare screens. It goes to screen 2, then back to
screen 1, which was paused at frame 48. Screen 1's tiles must draw no frame but 48 on their way
back (h129's fault, fixed in 0.6.88, was a screen replaying from frame 0 up to its frame). Since at
least 0.6.113 the check failed on testpc and desktop with one stray frame 1.

The check reads the frame numbers from window captures taken between the Page_Up key and blik's
`show` line. It reads each capture through blik's LAST layout line (where each tile sits). Until
blik lays out screen 1, that line is still screen 2's. Screen 2 had never been shown before, and a
new screen starts at frame 0 and plays (video_tiles.rs, the `None => (0, true)` arm). So a capture
taken in those first milliseconds reads screen 2's own tile, just past frame 0: frame 1. Nothing in
blik drew a wrong frame.

The proof: each capture now records how many tiles its layout line had. In both runs here, frame 1
was read through screen 2's two-tile layout and never through screen 1's four-tile layout:

    NOTE  T-359 paused way back: 2 captures, through screen 1's layout [], through screen 2's [1]
    NOTE  T-359 paused way back: 3 captures, through screen 1's layout [], through screen 2's [1]

The check now judges only the captures read through the shown screen's own layout, and prints the
rest.

The playing variant (0.6.113's "stray 63 after 62") gets one more correction. blik prints the show
line in the same frame that sends the cores their unpause. So any frame past the resume frame reaches
the screen only after the line, and a capture that reads one has merely read the line late. h129's
fault is frames BEFORE the resume frame, and those are the strays there now.

## Key files walked
- `scripts/video-test.py`:
  - `watch_show`: each capture keeps its layout's tile count beside the bands read;
  - `way_frames`: splits the frames by the layout they were read through;
  - the two "on its way back" checks use it, with a `NOTE  T-359` line each run.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik's `blik: tiles N ... focus` line changes in the frame that draws the new
  layout. **Would break if:** the line came a frame early; a capture would read screen 2's picture
  through screen 1's rects. `band_of`'s marker check then reads None, so no false frame.
- **Risk:** the way back now takes about 100 ms. In both runs no capture fell on screen 1's layout
  before the show line, so a one-frame flash there would slip past this check. h129's fault (a
  replay from 0, seconds long) would not slip past. **DESIGN bet:** D-296.

## How to verify
- Here (desktop), the binary of c49a3e4 + 4cac404: `PARTS=clipsync python -I scripts/video-test.py`
  twice: 15/15 checks PASS each, 13 s each (2026-11-24 12:51).
- testpc, 0.6.122's package binary: once inside the release's installed-test (video 70/70, 50 s) and
  once alone (`PARTS=clipsync sh scripts/fleet-installed-test.sh BLIK testpc "video"`, 15/15, 15
  s), 2026-11-24 12:58 - 13:01. The second run had one capture through screen 1's layout, and it
  read 48:

      NOTE  T-359 paused way back: 4 captures, through screen 1's layout [48], through screen 2's [1]

  So the check does see screen 1 when a capture falls there, and frame 1 again came only from
  screen 2.
- An earlier try on testpc (2026-11-24 12:56) was refused, not run: a script file left uncommitted
  made scripts/ differ from HEAD, and the fleet ships committed files only (D-294).
