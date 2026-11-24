# 0403 - alt+enter's fill holds the view tiles too (T-363)

- **Date:** 2026-11-24
- **Commits:** see the git log for T-363 (the code with this entry)
- **Tier:** 2
- **Decisions:** D-276 (its pause, now for every kind of tile)
- **Done when:** under `tile_fill = "pause"` a fill holds each other view tile's video (paused, muted
  per `tile_sound`), slideshow and collage video cells and gives each back at its end; video-test's
  `tilesize` gains the view-tile case, failing on 0.6.122 and passing after; the owner's h167-fill.sh

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-24: "alt+enter used on tile maximazes it, but at first version it paused all
other media, which is what we wanted, now it's stopped working, alt+enter on any tile and everything
in background which user can't see plays".

A fill (alt+enter or a double click, D-276) shows one tile over the whole window and holds the
others. In 0.6.82 every tile a media library organizer opened was a plain tile, a bare mpv core, and the hold paused
those cores. Its comment said what it skipped: "nothing ... for a view tile, which keeps its own
state". Since a media library organizer 6371e6cd (2026-11-15) a media library organizer opens every list as a view tile, a whole blik view in
the cell (D-260, D-304). From then on a fill held nothing, and the hidden tiles played on, with
their sound.

Now a view tile is held as well:
- its video pauses (and is muted under `tile_sound = "all"`, as a plain tile is);
- its slideshow stops;
- its collage's playing video cells pause.

What each had is kept and given back when the fill ends. A tile you paused yourself stays paused,
and the slideshow's interval starts again from zero. `[video] tile_fill = "play"` still keeps every
tile playing behind a fill, for one tile's picture beside another's sound.

## Concepts explained
- **A plain tile and a view tile:**
  - a plain tile is one mpv core drawn in its cell;
  - a view tile is a whole blik view (its own list, viewer, grid, collage and slideshow) drawn
    in the cell, with a core for its video inside it.

  The hold had code for the first only.
- **The marker:** the tiles window keeps a `Held` per held tile, so it knows whom to give back. For a
  view tile it is only a marker; the view keeps its own record (`ViewHeld`), since only the view knows
  its slideshow and collage.

## Key files walked
- `crates/blik/src/video_tiles.rs` - `hold` / `release`: a view tile goes to its own `fill_hold` /
  `fill_release`, a plain tile as before.
- `crates/blik/src/main.rs` - `App::fill_hold`, `App::fill_release`, `ViewHeld`; `--verbose` prints
  `blik: view held video true slideshow false cells 0` at each hold.
- `crates/blik/src/collage_video.rs` - `CellCores::hold` / `release`: the playing cells pause and
  come back.
- `scripts/video-test.py` - `tilesize`: tile 3 is now a view tile started as a media library organizer starts it
  (`--tile-view`), playing and muted by its own socket; the fill must pause it and give it back.

## Results on 0.6.123
- testpc, `PARTS=tilesize` on the dev binary: 5 of 5; on 0.6.122's binary the fill check FAILs, the
  view tile still playing.
- The package's replay (`ROUTES=all`): 145 of 145, h167-fill's four checks among them.
- The owner's h167-fill.sh on the installed 0.6.123 (H-167, 2026-11-24): every CHECK ok, one tile
  filled, the other two held, their videos paused, all three back at the second alt+Enter.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a hidden view tile runs no slideshow step while it is held. Its frame is not drawn
  during a fill, and the slideshow's flag is off. **Would break if:** a later change runs a hidden
  view's logic each frame; the flag still holds it.
- **Assumed:** a collage's cells do not resume on their own while hidden. `collage_video.rs` never
  sets `pause` itself, and the cells' logic runs only when the view is drawn. **Would break if:** a
  cell's core restarts during the fill (a new page); that cell then plays until the fill ends.
- **Risk:** the regression came from a change in a media library organizer (view tiles for every list), not in blik.
  blik's suite tested the fill on plain tiles only. Now one of its three tiles is a view tile.

## How to verify
- `PARTS=tilesize` on the dev binary (testpc, through the fleet): the fill check names the view
  tile; it FAILs on 0.6.122's binary and PASSes after.
- The owner's h167-fill.sh on 0.6.123; `ROUTES=h167 python -I scripts/route-replay.py` replays its exact
  starts (dev: PASS; 0.6.122: step 1 FAILs, nothing held). Its first dev run caught the script's own slip:
  one q closes one tile, only the last quits, so step 3 reads "q three times".
