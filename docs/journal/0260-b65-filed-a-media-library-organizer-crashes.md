# 0260 - B-65 filed, a media library organizer's crashes read: the frame lines ruled out, thumbfast in tiles, libmpv's log

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2 (a benchmark filing that closes T-198 and opens T-201; rulings D-254, D-255
  that open T-202, T-203)
- **Decisions:** D-254 (thumbfast names per core), D-255 (`--log-file`); T-164's done-when
  agreed (D-253)
- **Done when:** T-198's "a ratio within 1.3x closes it as the lines' cost, a higher one
  opens a cause row"; a media library organizer's handoff (its T-710) answered or filed

> Plain English for an owner who does not read Rust fluently. The numbers are in
> BENCHMARKS.md, section "B-65, laptop's AV1 without the frame lines"; this entry says
> what they mean and what a media library organizer's crash report changes.

## What + why
Two handoffs came in overnight and are applied here, then deleted.

**bench_kit, B-65: the frame lines were not the cost (T-198 done, T-201 opened).** In B-61
blik used 1.82x mpv's CPU on laptop's AV1 clip with its per-frame lines on, against 1.27x
in B-55 (0.6.63) without them. The kit ran the same step without the lines: 12.2 % against
mpv's 7.0, 1.75x. So the lines cost nothing that shows, and blik itself grew 3.0 points
since 0.6.63 while mpv stayed put. The per-thread notes place the growth: blik's main thread
4.0 -> 5.8 % and the OSC script libmpv runs inside blik 1.2 -> 2.3 %, where mpv's own OSC
takes 1.0 % on the same clip. Something blik does each frame since 0.6.63 likely makes the
OSC redraw more often. That is T-201's to find, after T-164 (the owner's order: the image
side first).

**a media library organizer: three crashes and three asks (T-202, T-203 opened, rulings D-254, D-255).** a media library organizer now
keeps each blik's stderr and read the owner's core dumps:
1. 2026-11-07 23:14, SIGBUS, 134 threads, started with `--mpv-profile`: inside libmpv,
   `overlay-add` copying an image file (`cmd_overlay_add` -> `memcpy_pic` -> memmove). a media library organizer's
   lead: thumbfast, which the owner's `[a media library organizer]` profile loads, names its helper's socket and
   its thumbnail file by the process id (thumbfast.lua lines 262-265). mpv runs one core per
   process, so for mpv that is unique. In blik's tiles window every tile is a libmpv core of
   one process: each tile loads the profile, each starts its own thumbfast, and all of them
   share one thumbnail file. One helper truncating that file while another core's
   `overlay-add` reads it is a SIGBUS of exactly this shape. Read from blik's code
   (`video_tiles.rs` makes each tile with `Video::new`, `Video::new` gives each core the mpv
   folder and the profile) and from thumbfast's; that it is the crash stays UNVERIFIED until
   T-202's headless proof shows the shared socket. The owner ruled: each core its own
   thumbfast names (D-254).
2. 2026-10-27 21:22, SIGSEGV, 43 threads, `--mpv-profile`: four libmpv frames without names
   (that libmpv build's debug info was not found). Not placed; the owner's blik has no debug
   info either.
3. 2026-10-24 17:46 and 17:47, SIGABRT twice: libmpv's `__assert_fail` called from a blik
   thread. That is D-198's grid abort (libmpv 0.41's software renderer asserts on a turned
   frame), fixed in 0a4158b at 17:52 the same day and shipped in 0.6.48.
4. 2026-11-01, mpv itself in libdav1d: not blik.

The asks:
- **libmpv's own log** for the next crash: `--log-file=PATH`, ruled as D-255 (T-203): mpv's
  own log file per core, the viewer's at PATH, a helper's tile at the helper's own path, the
  window's tiles at PATH-tileN, the grid's cores not logged, `log-file` in `--version`.
- **The SIGBUS lead:** T-202 above.
- **Tiles past 9:** blik already refuses the 10th tile (`tiles::MOST`, since T-161, from
  a media library organizer's own grid template): `blik-tile-open` answers "blik-tile-open: 9 tiles at most" and
  the helper exits 1 with that line. No headless check covered it; T-203's done-when adds one.

T-164's done-when was agreed as drafted ("Agree as drafted", 2026-11-08); the owner put
a media library organizer's two fixes first, as 0.6.72 with T-091's assess line.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** B-65's 1.75x is blik's own growth, not the box: the box, its packages and its
  foreign load read as in B-61. **Would break if:** the kit's B-55 ran with a different OSC
  or mpv config inside blik; T-201 measures both builds on one box first.
- **Assumed:** a media library organizer's SIGBUS is the shared thumbnail file. **Would break if:** T-202's proof
  shows one helper per tile on distinct sockets already; then the fix is not made and a media library organizer
  hears the lead did not hold. **DESIGN bet:** D-254.
- **Assumed:** a log per core in mpv's own format is what a media library organizer reads best (it passes mpv's
  `--log-file` already). **DESIGN bet:** D-255.

## How to verify
- BENCHMARKS.md, the B-65 row and its section; the kit's files on desktop under
  `~/tmp/bench-2026-11-08/laptop/blik-b65/image_viewer_organizator/bench/results/`.
- `git show 0a4158b -- crates/blik/src/video.rs` (the `video-rotate=no` of the grid's cores,
  crash 3).
