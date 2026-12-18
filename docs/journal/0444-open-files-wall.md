# 0444 - The 59th tile took the tiles window down: blik raises its open files limit (T-417, D-393)

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** D-393
- **Done when:** at a soft limit of 300 a tiles window takes 24 tiles (raised), and with the hard limit at
  300 the 17th tile is refused by its line while the window plays on; both on testpc

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-417's first ladder on testpc (journal 0442's bench; H.264 and HEVC, 1920x1080 and 3440x1440) stopped all
four times at the same place: "tile 59 of 99: its socket did not answer within 30 s". The same tile at every
codec and size is a fixed limit, not load. The bench now reads the window's open files: 85, 165 and 277 with
4, 9 and 16 tiles, so 16 a tile and 21 for the window. testpc's fleet unit runs with a soft limit of 1024
(systemd's default for a unit; the hard limit is 524288), which allows about 62 tiles, less what a tile
opens on its way in. At a soft limit of 300 the wall moved to tile 17, as the count predicts, and the
window's last lines said what happened: `XIO: fatal IO error 24 (Too many open files) on X server ":1"` and
the window gone (0 open files): every tile died with it, not only the one refused.

D-389 promised 99 tiles; 99 need about 1605 files. The fix:
- `raise_open_files()` first thing in `main`: the soft limit to 8192, the hard limit permitting. A line on
  stderr when the kernel refuses (fail loudly).
- `blik-tile-open` checks `files_room(open, limit)` after `room`: a tile two tiles short of the limit is
  refused with "no room for another tile: N of M open files in use, a tile takes about 16", which the
  helper prints before it exits 1, and the window plays on.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Soft and hard limits:** a process may raise its own soft limit up to the hard one without privileges.
  The soft 1024 exists for programs using `select`, whose descriptor sets end at 1024; a program that waits
  with `poll` or `epoll` raises it itself (systemd's own advice). Rust's standard library does not on Linux.
- **Why 8192 and not the hard limit:** some libraries close every descriptor up to the limit before they
  start a child process; at 524288 that is half a million calls per spawn.

## Key files walked
- `crates/blik/src/main.rs` - `raise_open_files`, `open_files`, `OPEN_FILES_WANT`.
- `crates/blik-core/src/tiles.rs` - `FILES_PER_TILE`, `files_room` and its test.
- `crates/blik/src/video_tiles.rs` - the check in `blik-tile-open`.
- `bench/tile-stress.py` - `fds`, `why_stuck`, the `open_files` metric.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no library in blik's process waits with `select` on a descriptor it opened. **Would break
  if:** one does, past 1024 open files (past about 62 tiles): memory past the set is written. Checked once:
  64 tiles of a 320x180 clip all started and played on testpc (about 1045 files at 16 a tile, B-96), no crash;
  the count at 64 was not read, the window missing the bench's 2 s check (fixed, 2582853).
- **Assumed:** 16 files a tile holds for H.264 and HEVC on VA-API. **Would break if:** another hwdec or a
  network stream opens more; `files_room` reads the live count, so only the two-tile margin rests on it.

## How to verify
On testpc: `ulimit -Sn 300` then `python -I bench/tile-stress.py --counts 16,24 --codecs h264 --secs 3`
reads 24 tiles SMOOTH with "of 8192 allowed"; `ulimit -n 300` (both limits) refuses tile 17 with the line
and the window's open files stay above 0.
