# 0462 - a tile's `shown` line reaches the helper that opened it (T-486)

- **Date:** 2026-12-21
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new; D-405, T-418 (journal 0441)
- **Done when:** a `--tile-into` helper run with `--verbose` prints `blik: shown index=I
  kind=K asked_unix_ms=A shown_unix_ms=S ms=D` for each item its tile makes current, a view
  tile's too; a tile the window opened itself prints `blik: tile N shown ...` on the window's
  stdout under `--verbose`; `--version` names `tile-shown` (video-test's rowclick and mute
  parts; a unit test in blik-core's `ipc.rs`).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The organizer times how long a new tile takes to show its first item (its a media library organizer:B-124) and asked
for the window's `shown` line (T-418) per tile. A window a helper starts has no stdout, so
the line travels as an event, `blik-shown`, on the helper's own connection to the window,
and the helper prints it. `asked` is when the window took the tile's `blik-tile-open` for
its first item, and the core's `start-file` for each next one; `shown` is the first drawn
frame of that item.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Two clocks, one moment each:** libmpv's event thread stamps `START_FILE` in unix ms the
  moment the event arrives, before it asks the core anything; the render stamps the first
  frame. The first frame takes the stamp with an atomic swap to 0, so the next item's line
  never reuses the last item's start.
- **A view tile has no stdout of its own:** its `App` queues its lines (`shown_queue`) and
  the window drains the queues once a frame, sending each to the tile's helper.
- **The ask before the load:** a view tile's video loads in the window's `tiles_frame`, before
  the view's own `frame_ui` takes the ask, so the first run's video view tile printed nothing
  (the load's count is taken only when an ask waits). The window now takes the view's ask
  just before its video frame, as the window's own frame does for its video.
- **A count, not a flag:** each tile remembers the core's `loads()` at the last line it
  sent; a first frame with a higher count is a new item's. A seek's frame has the same count
  and sends nothing.

## Key files walked
- `crates/blik/src/video.rs` (`started_unix`, `first_frame_asked`), `video_tiles.rs`
  (`tiles_shown`, `send_shown`, `opened_ms`), `main.rs` (`shown_out`, `Shown`, `note_ask` for
  view tiles), `tile_into.rs` (the helper prints the event), `crates/blik-core/src/ipc.rs`
  (`event_shown`, `shown_of`), `scripts/video-test.py` (rowclick, mute).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a tile's core is made once (it is: `tile.video` is set once at its start), so
  its `loads()` only grows. **Would break if:** a tile's core were restarted; its count would
  start over below the remembered one and its lines would stop.
- **Assumed:** `kind` from the tile's list (`files`, replaced by `loadlist ... replace`). A
  list appended by a socket command the window does not see would name a file by the wrong
  place; the kind falls back to `video` past the list's end.
- **Left as is:** the first item's `asked` includes the controller's own wait between
  `blik-tile-open` and its `loadlist` (a media library organizer opens empty, then loads); that is the organizer's
  real "new tile" time.

## How to verify
`PARTS=rowclick,mute python -I scripts/video-test.py`: each rowclick helper's stdout holds
its tile's lines (the core tile's index 0 and 1, the view tiles' first), mute's window prints
`blik: tile 1 shown` and `blik: tile 2 shown`. `blik --version` names `tile-shown`.
