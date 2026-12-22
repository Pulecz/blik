# 0407 - the tiles window's bar (T-364)

- **Date:** 2026-11-24
- **Commits:** the feat commit with this entry
- **Tier:** 2
- **Decisions:** D-358, D-363 (DESIGN 40.2, 40.7)
- **Done when:** DESIGN 40 ruled (the owner approved the canvas, 2026-11-24); a video-test part clicks
  each button and reads its effect; journal (T-364's row)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-24: watching two or more tiles needs many keys, and the mouse does very little.
The tiles window now has a bar of its own, a 36 px strip at the bottom by default. It never covers
a tile: the tiles get the rest of the window. `[video] tiles_bar = "top" | "left" | "right" |
"off"` moves it or turns it off. The buttons, in order:
- grid / centre / best: the current layout is lit, a click sets that one;
- pause / play every tile (alt+p, NEW): any tile playing pauses them all, all paused plays them all;
- sound on every tile / the focused one (alt+a, NEW): flips `tile_sound` for the session;
- the focused tile larger / smaller (alt+] / alt+[);
- the window's fullscreen (f11).

The reorder mode's button comes with T-365, and the controller's buttons with T-367. Each button's
tooltip names its words and its key. A screen reader reads the words, not the icon's code point.

Pause all reaches each kind of tile. A plain tile's mpv is paused. A view tile, the kind the media
library organizer starts for every list, pauses its video or, on pictures, stops its slideshow; play
all starts that slideshow. While a tile fills the window, the held tiles get the new state when the
fill ends.

Clip screens show no bar. They have their own transport that keeps every tile on one frame, and a
bar's pause all would go around it (D-296).

## Concepts explained
- **A strip of its own.** The window's area is split once per frame: the bar's rectangle and the
  tiles' rectangle. Everything the tiles did with the window's rectangle (layouts, clicks, the
  status plate) now uses theirs, so a click on the bar never reaches a tile's mpv.
- **egui's top widget wins.** The whole window is one large click area, made first. The bar's
  buttons are made after it, and egui gives a click to the last widget made under the pointer, so
  a button takes its click before the window's area sees it.

## Key files walked
- `crates/blik/src/video_tiles/bar.rs` (NEW): `split` (the strip per edge, none on a too-small
  window), `App::tiles_bar` (the buttons, their verbose places, the click), its unit tests.
- `crates/blik/src/video_tiles.rs`:
  - `Tiles::any_playing`, `pause_all`;
  - `TilesSound` / `TilesPauseAll` in `tiles_command`;
  - the outline held while the pointer is over the bar;
  - `clip_screens_open`.
- `crates/blik/src/main.rs`: the split before `tiles_content`; `view_playing` / `view_pause` for a view
  tile; `key_texts` per mode for the tooltips.
- `crates/blik/src/chrome.rs`: eight Phosphor icons and `face`.
- `crates/blik-core/src/config.rs` `TilesBar`; `input.rs` the two commands and keys; default-config.toml.
- `scripts/video-test.py` `tilebar_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 36 px off every tiles window is acceptable (D-358's case against). **Would break if:**
  the media library organizer's saved layouts expect the whole window; `tiles_bar = "off"` gives it
  back.
- **Assumed:** play all on a picture view tile starting its slideshow is what "plays every tile"
  means (DESIGN 40.2, 40.4's middle button). **Would break if:** the owner wants play all for videos
  only; then a view on pictures would be left alone.
- **Limit:** a view tile's collage cells are not paused by pause all (the fill's hold does pause
  them).
- **Risk:** every tiles part of the video suite now runs with the bar: a part that assumed the
  tiles fill the window's height fails until it reads the tiles' own rectangles.

## How to verify
- `PARTS=tilebar just video-test`.
- The owner's h168-bar.sh, its start and a minimal route replayed headless:
  `ROUTES=h168 python -I scripts/route-replay.py` (route_h168_bar).
- By hand: `blik --tiles A.mkv B.mkv`, hover a button for its tooltip, click each.

## Web UI KB feedback
- The delivery lesson (lessons/delivery.md: comparisons go to a local html file, never a cloud
  artifact) has an exception the owner made on 2026-11-24. A design the owner asks for with "/design"
  or "using claude design" goes to a Claude Design canvas: DESIGN 40 went there, and the owner
  reviewed and approved it. The default stays the local file.

## Results
- testpc: tilebar 9/9; its top check fixed in c34c26d. The alt+l plate check read the bar's glyphs
  until b49e59f / 68093bc.
- testpc's full video suite on 68093bc: 480/480 in 297 s of its 309 s budget.
- 0.6.124's package (sha256 90874cba..., with `chrome-icons`) on testpc: chrome-test 118/118,
  dialog-test 32/32, ipc-test 266/266, the video suite 488/488 in 293 s of its 309 s budget;
  route-replay `ROUTES=all` 201/201 here, h168's 56 among them.
- H-168 on 0.6.125 (2026-11-25, h168-bar.sh, two runs): the layouts, the sound on every tile and back,
  and grow / shrink each came (centre, best, `tile_sound_all`, share50 / share60); no click reached the
  pause button in either run (no `tiles bar click pause_all` line), so steps 3-4 FAILed as not done;
  the owner's word: all good, the tones heard together (y).
