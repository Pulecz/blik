# 0285 - i on a tile shows blik's info panel

- **Date:** 2026-11-10
- **Commits:** (this) the keys, the focused tile's lines and panel, `PARTS=tileinfo`
- **Tier:** 2
- **Decisions:** D-278
- **Done when:** i toggles blik's panel in the focused tile's cell with `[info] video_fields` from that
  tile's core and list (no size or date on an http tile), the lines follow a focus move; shift+i
  toggles mpv's stats page on the focused tile; both key sets; a view tile keeps its own i;
  `PARTS=tileinfo`: the lines equal mpv's for the focused tile, shift+i changes its corner (T-231).

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner at H-122: "these are all libmpv windows, no blik with i, why?" A tile is a bare libmpv core
(D-226): blik keeps a few keys for the tiles (focus, fill, close, order, size, layout) and gives every
other key to the focused tile's mpv, so i on a tile showed mpv's 5-second stats, while i on a single
video shows blik's own panel (D-274). Ruled "blik's panel per tile": now `[keys.tiles]` holds i and
shift+i too. i draws blik's panel at the top left of the focused tile's cell, with the same fields as
a single video, read from that tile's own core and its own list; when the focus moves, the panel
moves with it and shows the new tile. shift+i turns mpv's stats page on and off on the focused tile.
Both key sets, `--keys=mpv` included. A view tile (`--tile-view`) is a whole blik view and keeps its
own i, as before.

## Concepts explained
- **Each tile its own copy of the values.** Every tile's core already reports its eleven info values
  to blik's event thread (journal 0280), so the panel reads the focused tile's copy and never waits
  on a core. The tile's place in its list comes the same way (`playlist-pos`), its name, size and
  date from the file it plays; a tile that plays a URL (the media library organizer's http tiles)
  has no size or date line.
- **One panel for both.** The tile's panel is the same drawing a picture and a single video use
  (`draw_info_panel`), clipped to the tile's cell, so it looks the same everywhere.

## Key files walked
- `crates/blik-core/src/input.rs`, `crates/blik-core/default-config.toml` - i and shift+i in the
  tiles table; the tiles test checks both key sets.
- `crates/blik/src/video_tiles.rs` - `App::tile_info_lines` (the lines, once a second or at a focus
  move, `blik: tile info N: ...` under `--verbose`), the panel in `tiles_content`, a view tile's own
  i in `tiles_key`.
- `crates/blik/src/video.rs` - `Video::playlist_index`.
- `crates/blik/src/main.rs` - shift+i (`video_stats`) on the tiles goes to the focused tile's core.
- `scripts/video-test.py` - `tileinfo_part` (`PARTS=tileinfo`, with T-230's checks).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one `i` switch for the whole window is enough (the panel follows the focus). **Would
  break if:** the owner wants every tile's panel at once; then each tile draws its own, a loop over
  the tiles instead of the focused one.
- **Assumed:** a tile's list in blik (`files`) is in the core's own order. **Would break if:** a
  controller reorders a tile's playlist over its socket; then the name comes from the core's `path`.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik-core --features wasm tiles_keep_only
PARTS=tileinfo just video-test
BLIK=/usr/bin/blik PARTS=tileinfo python -I scripts/video-test.py    # 0.6.82: FAILs
```
Results: `just test` 573, `just test-minimal` 469, clippy clean in both feature sets. `PARTS=tileinfo`
(2026-11-10, the owner's encoder paused): 4 PASS. Clips of 1280 x 720, 960 x 720 and 640 x 480: i
showed tile 2's lines (`960 x 720 px`, `MKV, H264`, `30 fps`, `audio aac mono`, `SDR bt.709
bt.1886`, all equal to `mpv --no-config`'s), and after ctrl+Tab tile 3's (`640 x 480 px`, `SDR
bt.601-525 bt.1886`, `1/1`, its size and date); shift+i's stats page changed the tile's corner by
23 % and left no trace when off. 0.6.82 FAILs all 4.
