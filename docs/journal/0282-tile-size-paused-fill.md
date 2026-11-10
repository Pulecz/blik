# 0282 - Resize the tiles; a fill pauses and mutes the others

- **Date:** 2026-11-10
- **Commits:** (this) alt+] / alt+[, the held tiles, `[video] tile_fill`, `PARTS=tilesize`
- **Tier:** 2
- **Decisions:** D-276
- **Done when:** alt+] makes the focused tile the big one at 1/2, then 3/5, 2/3, 3/4, 4/5 of the
  width, the others stacked beside it; alt+[ steps back and from 1/2 returns to the layout before;
  `["blik", "tile_grow"]` / `["blik", "tile_shrink"]` on a tile's own socket do the same; a fill
  pauses and mutes the other tiles and leaving it gives each its own pause and mute back;
  `[video] tile_fill = "play"` keeps them playing; `PARTS=tilesize just video-test` (T-226).

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-10: "resize the tiles, have one go larger, other goes smaller and also option to
go fully fullscreen for a while (other tiles get paused and muted)", ruled "Pause + mute others".

- **alt+]** makes the focused tile the big one: it moves to the first place, and the window shows it
  large on the left with the other tiles in a column on its right. Each further alt+] gives it more
  of the width: 50 %, 60 %, 67 %, 75 %, 80 % (then no more). **alt+[** steps back; from 50 % the
  window returns to the layout it had (grid, centre or best), as alt+l does too.
- **The fill** (alt+enter, a double click) now pauses every other tile and, with `tile_sound =
  "all"`, mutes it too (with "focused", the focus already mutes it). Leaving the fill (alt+enter,
  a double click, Esc) gives each tile back what it had: a tile you had paused stays paused, one you
  had muted stays muted. Tab while a tile fills the window holds the tile it leaves and lets the
  one it shows play. `[video] tile_fill = "play"` keeps today's fill, where the others go on.

## Concepts explained
- **Held, then given back.** At the fill blik notes, for each other tile, whether it was paused
  (and under "all" whether it was muted), from the values the event thread already mirrors (D-243:
  no waiting on a core). Then it pauses and mutes. On the way back it undoes only what it did:
  a tile that was paused before is left paused.
- **One more layout shape.** The share is not a fourth layout name in alt+l's cycle; it lies over
  the current layout and goes away with alt+[ at 50 %, alt+l, or a layout set over the socket. The
  verbose line names it `share60` while it holds.

## Key files walked
- `crates/blik-core/src/collage.rs` - `BIG_SHARES`, `big_share` (+ a unit test).
- `crates/blik-core/src/input.rs` - `TileGrow` / `TileShrink` on alt+] / alt+[ (mpv 0.41 binds
  neither).
- `crates/blik-core/src/config.rs` - `[video] tile_fill` ("pause" / "play").
- `crates/blik/src/video_tiles.rs` - `Held`, `Tiles::set_fill` / `hold` / `release`, `share` and
  `layout_label`, the commands, every way the fill ends (Esc, a double click, a close).
- `scripts/video-test.py` - `tilesize_part` (`PARTS=tilesize`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the mirrored pause and mute are current when the fill starts. **Would break if:** the
  user pauses a tile in the same frame as the fill; that tile is then resumed on return.
- **Assumed:** a view tile (T-208) keeps playing during a fill: it is a whole blik view with its own
  state, and pausing it from outside would fight its slideshow. **Would break if:** the owner wants
  view tiles held too; then its App needs a pause hook.
- **Assumed:** a column of up to eight tiles beside an 80 % tile is still useful. **Would break if:**
  with many tiles the column's cells get too small to see; then the share's top step depends on
  the count.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik-core --features wasm big_share
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik --features heif,libwebp,wasm a_share_names
PARTS=tilesize just video-test
```
Results: the unit tests PASS (blik-core 481). `PARTS=tilesize` (2026-11-10, the owner's encoder
paused): 5 PASS. The fill held the two others at (paused, muted) and gave back (paused, unmuted) and
(playing, muted), as the user had set them. The big tile's width at 50 / 60 / 67 / 75 / 80 %: 1718,
2061, 2290, 2517, 2517 px in the rig's 3208 x 1416 px tile area: a 16:9 tile stops growing when its
height fills the window, so 75 % and 80 % look the same there; on a narrower window they differ.
0.6.81 FAILs 4 of 5 (no share, no hold); the fifth (each tile's own state back) holds trivially when
nothing was held.
