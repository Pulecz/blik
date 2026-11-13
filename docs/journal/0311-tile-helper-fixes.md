# 0311 - the video batch, release 1: no empty window after a killed helper, the header over the socket

- **Date:** 2026-11-13
- **Commits:** (the T-251 fix), (the T-253 sample lines), (the T-252 property), (the T-221 replay),
  (this) the docs; the release 0.6.89
- **Tier:** 2
- **Decisions:** D-301 (new), D-302 (new); D-227 (a socket per tile), D-232 (a tile's own header
  fields)
- **Done when:** T-251: a tiles window started by a `--tile-into` helper quits within 1 s of that
  helper's end when no tile came, a `tilesock` check FAILs on 0.6.88 and PASSes on the fix, a window
  started by hand still waits, a media library organizer told. T-252: on a view tile's and a plain window's socket
  `set_property http-header-fields` before the first `loadlist` answers `success`, the next http://
  read carries the field, the value shows nowhere. T-253: the cause named, a repro, the fix 3N.
  T-221: `arustiles` replays a media library organizer's real launch and FAILs on a leftover empty window.
- **Status:** T-251 and T-252 done. T-221 waits on the owner's a media library organizer play (H-131) and T-253. T-253
  not reproduced (0 of 20); its sample lines now tell the two causes apart, and the release's suite
  runs watch for it. a media library organizer's round 0353 (2026-11-12) applied: T-254 (a view tile's `keybind` first,
  S) and T-255 (the grid keys on a video tile, M, a ruling first) opened.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The video tasks in batches (the owner's plan of 2026-11-12): this is batch 1, the tile defects, in
one release.

**The empty window (T-251, D-301).** A helper started the tiles window in a session of its own, so
the window outlives it. a media library organizer kills a helper that has not shown its tile socket within 5 s. When
that helper was the one starting the window, the window came up, never got a tile request, and
waited forever. a media library organizer's retry then opened a second window beside it. Now the helper hands the
window its pid (`--tile-starter=PID`). The window watches that pid, and when the pid ends before any
tile came, the window quits. A window started by hand gets no pid and still waits.

**The header over the socket (T-252, D-302).** a media library organizer passes its login token on the helper's command
line, which any process of the same user can read for as long as the play lasts. A bare tile
already took `set_property http-header-fields`, because its mpv core handles the line. A plain blik
window and a view tile (a media library organizer's picture lists, which read `/blob` URLs) answered "property not
found": their own HTTP reads took the fields from the command line only. Now both take the property,
and the next http:// entry of a `loadlist` or `loadfile` carries it. It is write-only: no read gives
the value back, and blik prints it nowhere.

**The black sample (T-253).** One tile of `tilechurn` logged a whole black frame once while its
clip played (journal 0310). The mpv log around it reads the same as the good samples', line for line.
So it could not tell a black frame mpv drew from a read of the picture that failed. Each sample
now also names the OpenGL error and the pixel-pack buffer it met (only when there is one). A
sample under 0.9 is read again at the next render (`lit ... again after`). Twenty runs, four at a
time beside the owner's browsers and a six-tile a media library organizer play, never read dark. The cause stays open.

**The replay (T-221).** a media library organizer's handoff corrected two facts the replay was built on. a media library organizer sends
videos as local paths in one `loadlist ... replace`, not http:// lists, and it kills a slow helper
and retries into a new window. `arustiles` now does both. In its first combination, the first
helper is killed the moment it has forked its window, then the play goes into another window.

## Concepts explained
- **A pidfd.** Linux hands out a file descriptor that stands for one process (`pidfd_open`). It
  becomes readable when that process ends, so a thread can sleep in `poll` until then. That makes
  the end an event, with no timer and no polling. The window checks that its parent is still the
  pid it was given. A helper that died before the window looked is no longer its parent (the window
  was handed to another parent), so the window reads that as "ended".
- **Write-only, and what Debug prints.** Rust's `{:?}` prints a value's debug form. The header set
  is wrapped in a type whose debug form lists the field names only, so even a stray debug line
  cannot carry the token.

## Key files walked
- `crates/blik/src/tile_into.rs` - `start_window` adds `--tile-starter=<its own pid>`.
- `crates/blik/src/main.rs` - the flag's parsing and usage line; it goes with `--tiles` only.
- `crates/blik/src/video_tiles.rs` - `Starter` and `watch_until_gone`; the empty window's wait
  (`tiles_frame`) quits once the starter is gone; `mpv_set` names the new property.
- `crates/blik-core/src/ipc.rs` - `SetProp::HttpHeaderFields`, `HeaderFields` (its Debug), the
  value's parse (one string, `""`, or a list).
- `crates/blik/src/ipc.rs` - `ipc_set` replaces `IpcState.headers`.
- `crates/blik/src/video.rs` - `note_lit`: the GL error, the pack buffer, the second read.
- `scripts/video-test.py` - `tilesock` (the killed helper's window), `tilehttp` (the header over
  both sockets), `tilechurn` (`CHURN_HWDEC`, the dark lines in the detail), `arustiles` (local
  paths, the kill and the retry).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the helper is always the window's parent. **Would break if:** someone starts a tiles
  window with `--tile-starter` by hand, or a future helper starts the window through a shell; then
  the window reads its starter as ended at once and quits while it has no tile. **DESIGN bet:**
  D-301.
- **Assumed:** the empty window was part of what the owner saw as black tiles. **Would break if:**
  H-131's play on 0.6.89 still shows a dark tile; then T-253's lines (or the owner's tile logs) are
  the next evidence. Whether the empty window reached the owner at all is UNVERIFIED: a POSTMORTEM
  entry follows if H-131 says it did.
- **Assumed:** a view tile's and a plain window's http:// reads are all blik's own (pictures). **Would
  break if:** a view tile plays an http:// video: its mpv core gets the fields through `change-list
  ... append`, which libmpv's debug log may print into the tile's `--log-file` (UNVERIFIED, the same
  for fields given on the command line since D-232). **DESIGN bet:** D-302.

## Results (2026-11-13, the dev build against /usr/bin/blik 0.6.88)
- The box was busy throughout: preflight's load 9.4, the owner's browsers and a six-tile a media library organizer play.
- **T-251, `PARTS=tilesock`:** 0.6.88 FAIL, the window still up at 9.99 s; the fix PASS, the
  window gone 0.04 s after its socket came up; 22/22 checks, 8 s.
- **T-252, `PARTS=tilehttp`:** 0.6.88 FAIL, both sockets `property not found` and the picture
  refused (401); the fix PASS, `success` and 200 on both, the value in no command line and no blik
  line; 13 s.
- **T-221, `PARTS=arustiles`:** 0.6.88 FAIL, the killed helper's window stayed beside the play and
  the tiles window got half the screen (1720 of 3440 px); the fix PASS, no window left, the full
  3440 px; every tile read 1.0 lit on both builds; 8/8 checks, 37 s.
- **T-253, `RIGS=4 AS_GIVEN=1 PARTS=tilechurn,tilechurn,tilechurn,tilechurn`, five rounds:** 20 of
  20 PASS, 46-47 s a round; no sample under 0.9, so no second read was taken.
- Open tasks after this entry: 22 (21 open or waiting, T-144 parked).
- a media library organizer's report (handoff round 0363, base a media library organizer 3f0aea83): since a media library organizer 6bd81994, on a blik whose
  `--version` lists `socket-header-fields`, a media library organizer sends `set_property http-header-fields` on a view
  tile's and a plain window's socket before their first `loadlist`, off their command lines (a bare
  tile's since a media library organizer round 0359). The owner's count of `Bearer` over every running mpv and blik
  command line, 2026-11-13: 0 and 0 (T-252).

## How to verify
```
PARTS=tilesock,tilehttp,arustiles just video-test   # T-251, T-252, T-221
PARTS=tilechurn just video-test                     # T-253's lines in each tile's log
```
