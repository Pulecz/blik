# 0262 - `--log-file=PATH`: libmpv's own log, one file per core

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-255
- **Done when:** T-203's: unit test for the tile flags' round trip; a `logfile` part in `just
  video-test` (the viewer's file holds libmpv lines, a helper's tile writes its path,
  `--tiles` writes PATH-tile1, a grid preview writes none); the 10th `blik-tile-open` refused;
  `--help` and `--version`

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer keeps each blik's stderr since its round 0340, so blik's own warnings and a panic's
backtrace reach it. libmpv says nothing there: blik starts every core with `terminal=no`.
When blik crashed inside libmpv (journal 0260), nothing told what libmpv was doing. mpv has an
option for that, `log-file`: the core writes its own log, in mpv's format, into a file. a media library organizer
already passes `--log-file` to mpv.

`--log-file=PATH` (D-255) hands that option to blik's cores, one file per core, because two
cores writing one file would cut each other's lines:
- the viewer's core (the one that plays a video in the normal window) writes PATH;
- a tile a `--tile-into` helper asks for writes the helper's own `--log-file` (it travels with
  `blik-tile-open`, made absolute first, since the window may run in another folder);
- the tiles the window opens itself (`--tiles`, shift+w, and a helper's tile without its own
  path) write PATH-tileN, N the tile's number;
- the grid's video previews (short-lived cores, many at once) never log;
- blik's own lines stay on stderr;
- `--version` lists `log-file` after the cargo features, so a media library organizer passes the flag only to a
  blik that understands it (an older one refuses an unknown flag).

mpv opens the file when the core starts and truncates it, so a reused path holds one run.

## Concepts explained
- **mpv's log levels:** the log file is written at least at `-v -v` (debug). Measured on the
  rig: about 60-95 KB per core at the start (the version, the options, the file's tracks),
  then nothing in 8 s of steady 4K30 play; a seek, a new file or an error adds lines.
- **A capability word in `--version`:** the features line lists cargo features (what the
  build compiled in); `log-file` is not one, but a controller reads that same line to decide
  what it may pass, so it goes there too.

## Key files walked
- `crates/blik-core/src/ipc.rs` - `TileFlags.log_file`, its word in `words()` and `parse()`;
  `tile_flags_round_trip_through_their_words`.
- `crates/blik/src/video.rs` - `MpvConfig.log_file`, `Video::new`'s `log`, `tile_log`.
- `crates/blik/src/video_tiles.rs` - `OwnFlags.log_file`; a tile's log at its core's start.
- `crates/blik/src/tile_into.rs` - `window_args` keeps the log the helper's (the window it may
  start does not get it).
- `crates/blik/src/main.rs` - `MpvFlags` (`--log-file=PATH` and `--log-file PATH`), the usage
  text, `features_line`.
- `scripts/video-test.py` - `logfile_part` (`PARTS=logfile`, in the default set).

## Measured
`PARTS=logfile just video-test` 5/5 (1 s):
- `--version` ends `... comics log-file)`;
- the viewer's file: 111 `[cplayer]` lines, the line written before the run gone;
- the window's tiles 1 and 2 at `window.log-tile1` / `-tile2`, the helper's tile at its own
  `helper.log`, no `window.log`;
- 9 tiles open, the 10th helper exits 1 with "blik-tile-open: 9 tiles at most" (T-161's cap
  from a media library organizer's grid template, answered to a media library organizer);
- the grid's preview of a clip wrote no log.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv writes its log promptly enough that the lines before a crash reach the file.
  **Would break if:** its log thread still held them when the process died; then a media library organizer's next
  crash report has a log that stops early. UNVERIFIED (a crash cannot be made on purpose here).
- **Assumed:** a grid crash (D-198's kind, fixed) is rare enough to leave the previews
  unlogged. **Would break if:** a media library organizer reports a crash from a grid core; then they log too, to
  PATH-gridN. **DESIGN bet:** D-255.
- **Assumed:** a log of 60-95 KB per core start is small. **Would break if:** a list of many
  short videos in one core (each file adds its tracks and options): one run's file grows by
  tens of KB per file.

## How to verify
- `PARTS=logfile just video-test`; `cargo test -p blik-core tile_flags`;
  `cargo test -p blik tile_log window_args`.
- `blik --log-file=/tmp/b.log CLIP`, play, q; `head /tmp/b.log` shows mpv's version line.

## The owner's package test (H-110, 2026-11-08)
- `/usr/bin/blik` was the 0.6.72 package's binary (sha256 422e64d6...a944); tagged v0.6.72
  on 0bd88ae.
- `i` showed the assess line (journal 0259): "sharp 435, mean 117, blown 0.0 %, crushed
  0.0 %, noise 3 / 3 / 3".
- `blik --tiles` with the owner's own mpv folder and `--mpv-profile=a media library organizer` on two clips:
  thumbnails on both tiles' bars, no crash until the owner closed it (T-202, journal 0261).
- The script's own count of the thumbnail files said "CHECK FAIL: 0 files". The count was
  wrong, not blik: h110.sh started blik through a shell function in the background, and in a
  script file `$!` of a backgrounded function is the subshell that runs it, not blik, so the
  count looked for names under the wrong pid (shown in a scratch script: the background pid
  was `sh`, blik's stand-in its child). POSTMORTEM 2026-11-08. That the files carried blik's
  names under the real profile is UNVERIFIED by this run; `PARTS=thumbnames just video-test`
  (3/3) shows the names, and the thumbnails on both bars show each tile had its helper.
