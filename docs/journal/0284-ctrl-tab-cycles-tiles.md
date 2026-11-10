# 0284 - ctrl+Tab cycles the tiles beside Tab

- **Date:** 2026-11-10
- **Commits:** (this) the two keys and their test; the rig part with T-231 (journal 0285)
- **Tier:** 2
- **Decisions:** D-277
- **Done when:** ctrl+Tab / ctrl+shift+Tab are tile_next / tile_prev in `[keys.tiles]` and the
  built-in tables of both key sets; `?` lists them; `PARTS=tileinfo`: they move the focus, and with
  `keybind Tab` on a tile's socket Tab runs the bind while ctrl+Tab still cycles (T-230).

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, at H-122: "tab is used in a media library organizer for displaying a media library organizer IPC information, so the tab switching
between tile needs alternative key". a media library organizer binds its keys on each tile's own socket (mpv's `keybind`
command), Tab among them for its info panel, and blik lets a controller's binding win over its own
tables (T-169). So under a media library organizer, Tab on a tile shows a media library organizer's panel and no longer moves the focus to the
next tile. Ruled "Add ctrl+Tab": ctrl+Tab moves to the next tile and ctrl+shift+Tab to the previous
one, in blik's own keys and in `--keys=mpv`; Tab and shift+Tab keep doing it wherever nothing else
binds them. mpv 0.41 binds no ctrl+Tab, and a media library organizer binds none, so the key reaches blik on every tile.

## Concepts explained
- **Who gets a key first.** A key pressed over the tiles goes, in order, to a binding a controller
  made over a socket (`keybind`), then to blik's `[keys.tiles]`, then to the focused tile's mpv. A
  second key for the same action is how both a media library organizer's Tab and blik's cycling can live in one window.

## Key files walked
- `crates/blik-core/src/input.rs` - the tiles table (`c(Tab)`, `cs(Tab)`) and the test
  `tiles_keep_only_focus_fill_and_close`, now also under the mpv key set.
- `crates/blik-core/default-config.toml` - `[keys.tiles]`, the two lines and their comment.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** sway and winit pass ctrl+Tab to the window. **Would break if:** a desktop takes
  ctrl+Tab for itself; then alt+arrows and a click still move the focus. Checked headless on sway
  in `PARTS=tileinfo` (journal 0285).
- **Assumed:** a media library organizer never binds ctrl+Tab. **Would break if:** its Settings map gets it; then that bind
  wins again and the handoff names the clash.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test --release -p blik-core --features wasm tiles_keep_only
PARTS=tileinfo just video-test
```
Results: the unit test PASSes (blik-core 481). `PARTS=tileinfo` (2026-11-10, the owner's encoder
paused): ctrl+Tab and ctrl+shift+Tab move the focus; with `keybind Tab "set pause yes"` on the three
tiles' sockets Tab paused the focused tile and left the focus where it was, and ctrl+Tab still moved
it. On 0.6.82 both checks FAIL (ctrl+Tab went to the tile's mpv, which binds nothing).
