# 0281 - Reorder the tiles: alt+b the big place, alt+shift+arrows a swap

- **Date:** 2026-11-10
- **Commits:** (this) the keys, the swap, `PARTS=tileorder`
- **Tier:** 2
- **Decisions:** D-275
- **Done when:** alt+b in best, centre and grid puts the focused tile in the big place (best's first
  cell, centre's middle, grid's first), the focus with it; alt+shift+arrows swap the focused tile
  with its neighbour; each tile keeps its own core, socket, sound and mute; the tile-big word on a
  tile's own socket does alt+b for that tile; `PARTS=tileorder just video-test` (T-225).

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, 2026-11-10: "reorder the tiles, so e.g. in best layout I choose what should be the
largest one". The layouts place the tiles in the order they opened: `best`'s big cell holds the
first tile, `centre`'s middle the second. Now the order can change:

- **alt+b** gives the focused tile the layout's big place. The tile that was there takes the
  focused tile's old place (the two swap). In `grid`, which has no big cell, it is the top left.
- **alt+shift+left / right / up / down** swap the focused tile with its neighbour that way, so any
  order can be built step by step.
- On a tile's own socket (a media library organizer's tiles, T-169) `{"command": ["blik", "tile_big"]}` (and the
  `tile_move_*` words) act on that tile, whichever tile has the focus.

The focus moves with the tile, and a tile keeps everything it had: its video, its socket, its
sound and its own mute (D-269). Nothing restarts: only the cell each tile draws in changes.

## Concepts explained
- **A list in layout order.** The tiles live in one list, and each frame the layout gives one
  rectangle per position in that list. A swap exchanges two entries; the next frame draws each
  where its new position says. The sound is set again for the focused tile (it has a new
  position), which is how D-269's own mute already works on a focus move.
- **`blik CMD` on a socket.** blik's sockets already took `["blik", "<command>"]` for any blik
  command. On a tile's own socket the order commands first move the focus to that tile, so a media library organizer
  needs no new word and no tile number.

## Key files walked
- `crates/blik-core/src/input.rs` - `TileBig`, `TileMoveLeft` .. `TileMoveDown`, their names and keys
  in `[keys.tiles]` (mpv 0.41 binds none of them).
- `crates/blik/src/video_tiles.rs` - `Tiles::swap_focused`, `Tiles::big_place`, the arms in
  `tiles_command`, the tile socket's `Blik` arm; a unit test.
- `scripts/video-test.py` - `tileorder_part` (`PARTS=tileorder`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a swap reads better than a move that shifts every tile after it. **Would break if:**
  the owner wants "this one first, the rest keep their order"; then alt+b becomes a move to the
  front, a small change in `swap_focused`.
- **Assumed:** `best` keeps its pick of grid or big-with-a-strip after a swap (the shapes are the
  same, only the order changes). **Would break if:** tiles of different shapes make `best` pick
  another arrangement after the swap, and the moved tile is no longer the largest.
- **Assumed:** a media library organizer's tiles send `["blik", "tile_big"]` on the tile's own socket. **Would break
  if:** a media library organizer wants a window-socket word with a tile number; told by handoff.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik --features heif,libwebp,wasm the_big_place
PARTS=tileorder just video-test
```
Results: the unit test PASSes. `PARTS=tileorder` (2026-11-10, the owner's encoder paused): 4 PASS;
0.6.81 FAILs all 4 (no `to place` line: the keys and the word do nothing). The verbose `focus` is a
tile's number, not its place, so the check follows the order from the `to place` lines.
