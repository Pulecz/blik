# 0408 - the tiles' reorder mode (T-365)

- **Date:** 2026-11-24
- **Commits:** the feat commit with this entry
- **Tier:** 2
- **Decisions:** D-359, D-363 (DESIGN 40.3, 40.7)
- **Done when:** a video-test part reorders 4 tiles by clicks and reads the order, the undo and the
  cancel; journal (T-365's row)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-24: "all sources are displayed somehow and you click 1,2,3,4,5,6,7,8,9 and reorder
the tiles". The bar's reorder button, or alt+o, starts the mode:
- every tile dims and shows its place number large in its middle;
- a click gives a tile the next place, and its number turns to the accent colour;
- when one tile is left unpicked it takes the last place by itself, and the new order applies at
  once, so four tiles need three clicks;
- a right click undoes the last pick, and Esc leaves with the order unchanged.

While the mode runs, a click reaches no tile's mpv, and the videos play on. Place 1 of the new order
goes to the layout's big place, as alt+b does (best's first cell, centre's middle).

## Concepts explained
- **The order as a list of old places.** `tiles::reordered` (blik-core) turns the clicks into one
  answer: for each new place, the old place whose tile goes there. It is a plain function with
  unit tests, so the GUI only has to move the tiles once. Each tile keeps its core, its socket, its
  sound and its mute, because the tile itself moves, not its contents.

## Key files walked
- `crates/blik-core/src/tiles.rs` `reordered` and its test.
- `crates/blik/src/video_tiles.rs`: `Tiles::reorder_toggle`, `reorder_pick`, `reorder_undo`,
  `apply_order`; the dim and numbers in `tiles_content`; the click handling while the mode runs;
  `tiles_reorder_cancel` (Esc).
- `crates/blik/src/video_tiles/bar.rs`: the reorder button, lit while the mode runs.
- `crates/blik/src/style.rs`: `REORDER_DIM`, the bar's sizes.
- `scripts/video-test.py` `tilereorder_part`: four tiles of one colour each, so the order is read off
  the screen and not only from blik's own line.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a click on an already picked tile doing nothing is clear enough. **Would break if:**
  users expect it to undo that pick; the right click is the undo.
- **Assumed:** a fill ends when the mode starts, so every tile shows its place. **Would break if:**
  someone wants to reorder while one tile fills the window; nothing is lost, the fill only ends.
- **Risk:** the window socket's `blik-tiles-order` (T-367) must report the new order after a
  reorder; it does not exist yet.

## How to verify
- `PARTS=tilereorder just video-test`.
- The owner's h168-reorder.sh, its start and a minimal route replayed headless:
  `ROUTES=h168 python -I scripts/route-replay.py` (route_h168_reorder).
- By hand: `blik --tiles A.mkv B.mkv C.mkv`, alt+o, click C, then A.

## Results
- testpc: tilereorder 4/4; the full video suite 480/480 in 297 s of its 309 s budget.
- H-168's replay, 2026-11-24, before the release: on view tiles, the kind the media library
  organizer starts for every list, the mode took no click. A view tile draws its own widgets, and
  egui gives a click to the last widget made under the pointer; the mode read the area's response,
  made before the view tiles. In the mode one click sense now goes over the whole area after the
  view tiles. tilereorder had only plain tiles; its grey tile is now a view tile from a helper. Not
  shipped: found before 0.6.124's package.
- 0.6.124's package (sha256 90874cba..., with `chrome-icons`) on testpc: chrome-test 118/118,
  dialog-test 32/32, ipc-test 266/266, the video suite 488/488 in 293 s of its 309 s budget;
  route-replay `ROUTES=all` 201/201 here, h168's 56 among them.
- H-168 on 0.6.125 (2026-11-25, h168-reorder.sh, two runs): the mode, the picks, the order applied and
  the colours as expected (y). The owner's note: the right click opened mpv 0.42's context menu on the
  tile and seemed to cancel nothing. blik's log: every click in the mode still went to the view tiles'
  mpv (`video mouse MBTN_RIGHT down` before `tiles reorder undo 3`), and the undo did run, in the gaps
  too, but shows only as one number dimmed. Run 1 has no Esc inside the mode. T-384.
