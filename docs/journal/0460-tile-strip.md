# 0460 - each video tile's own strip: buttons, band, sound and its slider (T-479, T-473, T-480)

- **Date:** 2026-12-21
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; D-400, D-403 (round 2 approved), D-394, D-396
- **Done when:** under `tile_ui = "blik"` a bare video tile shows one 24 pt bar along its
  bottom (previous, back, pause, forward, next, the band, the sound icon) and its top row
  keeps only the controller's buttons, info, big, maximize and close; the band seeks, the
  sound raises a slider that sets the volume; a tile under 480 pt sends back and forward to
  the row's more list (video-test's t369, rowclick and firstrow parts; unit tests in
  `timeline.rs` and `buttons.rs`).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Round 2 of the tile controls (DESIGN 40.11, approved on H-186) moves the playing buttons off
the crowded top-right row into a strip of their own along the tile's bottom, in uosc's band
look the owner preferred over blik's first 4 pt line (H-183). The first build's volume line
at the bottom goes: a vertical slider rises from the sound icon only while the pointer asks
for it, so the band gets the width. The top row now holds what changes the tile rather than
its playback (info, the big place, maximize, close) and the controller's own buttons, which
leaves room for the media library organizer's buttons on smaller tiles.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **One layout function, pure:** `timeline::layout(rect, video)` returns every part's
  rectangle from the tile's rectangle alone. The drawing and the clicks read it, and the
  tests check it at 640, 400 and 175 pt without a window; a layout that depends only on its
  input cannot drift between the pass that draws and the pass that takes the click (T-471's
  lesson).
- **Overflow into the row's list:** `strip_buttons` returns the buttons the strip keeps and
  the ones it gives up; the row adds the given-up ones to its more list and shows the more
  button even when its own buttons fit (`fitted_in`'s new `more` flag).
- **A slider that holds itself up:** the column is raised by the pointer on the sound icon
  and kept by the pointer on the column (`slider_for`, the tile's number), so a pointer
  that merely passes over the tile's right side does not pop it.
- **Premultiplied constants:** `Color32::from_white_alpha` is not a `const fn` in egui 0.38,
  so a white at 25 % is written as its premultiplied form, `(64, 64, 64, 64)`.

## Key files walked
- `crates/blik/src/video_tiles/timeline.rs` (the strip, rewritten), `video_tiles/buttons.rs`
  (`tile_buttons`' `strip` flag, `strip_buttons`, `fitted_in`), `video_tiles.rs` (the frame:
  the strip's click, its rect and the slider's held from the tile's mpv), `style.rs` (the
  tokens), `chrome.rs` (the crossed speaker), `scripts/video-test.py` (t369, rowclick,
  firstrow).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the rig's scale is 1, so the slider's track sits 20 px under the column's top
  and 8 px over its bottom in t369's pixels. **Would break if:** the rig ran scaled; t369's
  volume press would land off 30 and fail loudly.
- **Assumed:** a bare tile always has a core (`video` true for the strip). A tile whose core
  has not started shows neither strip nor the playing buttons in its row until it has.
- **Left as is:** egui's default font has no 600 weight, so the band's times are the regular
  face at 13 pt (the canvas drew 600). The plate padding is blik's plate padding (8 x 4), not
  the canvas's 6 x 4.
- **Left as is:** uosc mode (`tile_ui = "uosc"`) keeps the full top row until T-477 removes it.

## How to verify
`PARTS=t369,rowclick,firstrow python -I scripts/video-test.py` on a build: the strip's
places, a band press seeks to 3/4, the slider at 3/10 sets 30 and a wheel notch 35, the
sound's click mutes, a 440 px window lists back and forward; the core tile's pause and next
clicked on the strip in rowclick; the strip's first lines all one layout. h184 shows it on
DP-1.

## The owner's look: h184 and its replay (H-188)
`h184-tile-strip.sh` (untracked, as every hNN.sh) starts one tiles window with two tone
clips under `tile_ui = "blik"` and a stand-in controller, `ctl.py`, written into its run
folder: rate up answers "rating 4" at once, new playlist (`slow=5`) "214 videos" after 3 s.
Eight steps: the strip, a slow click on pause (egui takes no click held past 0.8 s, so the
script says half a second), the band, the slider dragged, info, rate up, new playlist, then
the window at 900 x 500 for the narrow strip and the row's more list. Its last question is
T-476's: blik's strip the default from the next release, or not yet.
`scripts/route-replay.py` `route_h184` runs the script's command lines and its `ctl.py` text
(the same bytes), the script's route and a minimal one in another order (`ROUTES=h184`);
h183's route now runs only by name, its `timeline at` lines are gone.

## GUI KB feedback
- A slider raised by hovering an icon needs its own "keep" state (the tile it was raised
  for), or a pointer crossing the column's area from elsewhere raises it; hover on the icon
  raises, hover on the raised column keeps.
