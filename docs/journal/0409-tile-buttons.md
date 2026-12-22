# 0409 - the buttons inside each tile (T-366)

- **Date:** 2026-11-24
- **Commits:** the feat commit with this entry
- **Tier:** 2
- **Decisions:** D-360 (DESIGN 40.4)
- **Done when:** a video-test part clicks each tile button on a video tile and a picture tile and reads
  its effect; journal (T-366's row)

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-24: each tile gets its own buttons, top-right, shown on hover. Moving the pointer
over a tile now shows one row of buttons in its top-right corner. The row hides 2 s after the pointer
stops and comes back at the next move. Left to right:
- grid, on a view tile only: the tile's list as a grid (F8);
- previous / pause or play / next: on a picture the middle one starts or stops the slideshow;
- info: blik's info panel (i);
- sound, on a video: under `tile_sound = "focused"` the sound moves to this tile, under "all" this
  tile is muted or back (m);
- maximize, beside another tile: the fill and back (alt+enter);
- close: closes the tile (q).

A click focuses the tile first, then does what that tile's key does. A view tile, the kind the media
library organizer starts for every list, runs its own view's commands, as its keys do (D-278).

The row stays out of the way:
- a narrow tile drops buttons from the left: grid, info, previous / next first, maximize and close
  last;
- a tile under 60 px tall shows no row, and neither does the reorder mode;
- clip screens show no row, because their own transport keeps the tiles on one frame (D-296);
- on a video tile the row ends 64 px in from the right edge, left of uosc's volume column. blik cannot
  tell which cores loaded uosc, so every video tile keeps that gap; a core without uosc loses 56 px.

## Concepts explained
- **A hide that costs nothing.** While the row shows, blik asks egui for one repaint at the moment
  the 2 s run out, never a frame every refresh. That frame sees the time is up and leaves the row
  out.
- **The row's clicks are its own.** The row's area is known before the tile's mouse handling runs,
  and a press inside it is skipped there, so it never reaches the tile's mpv or the view tile's own
  click handling.

## Key files walked
- `crates/blik/src/video_tiles/buttons.rs` (NEW):
  - `tile_buttons` (which buttons a tile has) and `fitted` (the drops), both unit-tested;
  - `App::tile_row` (the row and its verbose places);
  - `App::tile_button` (the click).
- `crates/blik/src/video_tiles.rs`: the tile the pointer last moved over and when (`hover_moved`), the
  row drawn in `tiles_content`, its presses kept from the tile.
- `scripts/video-test.py`:
  - `tilebuttons_part`: a plain tile with two clips and a view tile on three single-colour pictures,
    each button clicked and its effect read on the tile's own socket or on the screen;
  - tilesettings' alt+l check reads the status plate above the bar's strip; it read the bar's glyphs
    since T-364, the risk journal 0407 named.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two sets of controls on a video tile (uosc's and blik's) are acceptable until T-369
  compares them. **Would break if:** they overlap on a small tile; the row sits above uosc's timeline
  and left of its volume column.
- **Assumed:** 64 px on every video tile is fine without uosc. **Would break if:** a narrow tile drops
  a button that would have fitted.
- **Risk:** the controller's buttons (T-367) join the row's left end and are dropped first.

## How to verify
- `PARTS=tilebuttons just video-test`.
- The owner's h168-buttons.sh, its start and a minimal route replayed headless:
  `ROUTES=h168 python -I scripts/route-replay.py` (route_h168_buttons).
- By hand: `blik --tiles A.mkv B.mkv`, move the pointer over a tile, click pause, then next.

## Results
- testpc, `PARTS=tilesettings,tilebuttons`: 24/24 (tilebuttons 11/11) after 68093bc; before it the row
  ran past a tile's edge in a build without `chrome-icons` (close placed at x 3454 on a 3440 screen).
- testpc's full video suite on 68093bc: 480/480 in 297 s of its 309 s budget.
- 0.6.124's package (sha256 90874cba..., with `chrome-icons`) on testpc: chrome-test 118/118,
  dialog-test 32/32, ipc-test 266/266, the video suite 488/488 in 293 s of its 309 s budget;
  route-replay `ROUTES=all` 201/201 here, h168's 56 among them.
- H-168 on 0.6.125 (2026-11-25, h168-buttons.sh): run 1 every CHECK ok, the video's pause and the
  pictures' slideshow seen (y, y); run 2 without the maximize. The owner's note: the close button's trash
  can reads as deleting the file, an X wanted (T-385).
