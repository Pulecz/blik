# 0306 - Clip screens: one transport for every tile, through a barrier on drawn frames

- **Date:** 2026-11-11
- **Commits:** 52f01d4 (the video-only build, broken since 0.6.82), 93287eb (a test without
  `turbo`); (this) the transport, the part; results in the next commit
- **Tier:** 2 (on a FAILed spike, ruled D-296)
- **Decisions:** D-296 (the shown-frame barrier, `framedrop=no`, drops reported), D-292 (HDR in
  software), D-265, D-226
- **Done when:** see TASKS T-217 (agreed with the 0.6.87 plan; its drops line ruled after S29c,
  D-296): mpv's transport keys act on every tile at once through a barrier that waits until every
  tile has drawn the target frame; spread 0 after every paused op, read from frame-number bands;
  five `.` and five `,` exact; playing, 0.25x and three loop wraps within 1 frame, each wrap from
  spread 0; drops reported per op with and without `framedrop=no`; a screen shown again resumes as
  it was (h128); the socket's pause, seek, steps, speed and time-pos act on the screen; HDR in
  software, one source's tiles byte-identical paused; `PARTS=clipsync` checks every line.

> Plain English for an owner who does not read Rust fluently.

## What + why
ffmpegger's second ask (DESIGN 27): judging a CRF by eye needs the clips to move together, "synced
play so . rolls each same frame" (the owner, h128). Until now each tile was its own mpv with its own
keys: Space paused one tile, `.` stepped one tile. On a clip screen those keys now drive every tile,
and blik makes sure every tile shows the same frame before it lets them go on.

## Concepts explained
- **A barrier on what is drawn.** After an op, blik waits until every tile has drawn the frame the
  op named. A player saying "I am at frame 96" is not enough: S29c (journal 0304) found the players
  report the position before the picture is ready, and starting them all at that moment made them
  skip frames to catch up. blik draws each tile itself, so it knows when a new frame of a tile has
  been drawn. It waits for that, then draws the tile once more, so the frame on screen is the one the
  position names.
- **Walking to a frame.** Forward a little, a core takes mpv's own single steps (cheap, 10-60 ms
  each); backwards or further it seeks exactly (a step back costs as much as a seek anyway).
- **The loop is blik's.** mpv has its own A-B loop per player, which S29 found drifts at each wrap.
  blik watches the reference: when it reaches B, every player is paused, sent to A through the
  barrier, and started again together.
- **A new file's old numbers.** When a screen changes, a reused player keeps reporting the old
  file's position for a moment. blik counts each player's "file loaded" events and ignores its
  values until the new file's count arrives.
- **HDR on the processor.** D-292: an HDR clip decodes in software so every tile of it renders
  the same. blik learns a clip is HDR only once it is open, switches that tile's decoder, and holds
  the barrier until the switch is done, so the decoder never restarts mid-play.
- **framedrop.** On clip screens mpv shows a late frame late instead of skipping it (D-296);
  `[video] clip_framedrop = "vo"` gives mpv's own behaviour, for comparing the drops.

## Key files walked
- `crates/blik/src/video_tiles/clip_transport.rs` (NEW) - `clip_transport` (an op from a key or
  the socket), `clip_op_start`, `clip_transport_frame` (each frame: what was drawn, HDR, the
  barrier, the loop's wrap), `clip_leave`, `clip_socket`.
- `crates/blik-core/src/clip_screens.rs` - `Op`, `op_for_key`, `speed_after`, `AbLoop`,
  `DropSum`, `move_for`, `spread`: the pure parts, unit-tested.
- `crates/blik/src/video.rs` - `drops`, `loads`, `fps`, `hdr`, `hwdec_current`, `take_drawn`,
  `redraw`.
- `crates/blik/src/video_tiles.rs` - a clip core's start options, a screen's leave and return,
  the transport keys in `tiles_key`.
- `crates/blik/src/ipc.rs` - the socket's intercept and `time-pos`.
- `scripts/video-test.py` - `band_clip`, `band_of`, `clipsync_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** ffmpegger's clips have one frame rate and timestamps from 0 (its handoff's item 5).
  **Would break if:** a clip starts at a non-zero timestamp; frame numbers would then be off by
  that start, and the barrier would never meet. **DESIGN bet:** DESIGN 27.
- **Assumed:** blik's own draw path drops like S29c's `bars` runs (D-296). **Would break if:** the
  part's drop lines show many while playing; then T-217 is reworked.
- **Assumed:** on clip screens nobody wants a tile's own pause or step. **Would break if:** the owner
  wants one tile alone; filling a tile (alt+enter) still pauses the others (D-276), and the
  transport keys stay screen-wide.
- **Risk:** a key pressed while a barrier runs builds on that barrier's target; a held `.` queues
  steps no faster than the tiles show them.

## A build nobody ran
Building this with `video` and without `ipc` (the transport's socket half is `ipc`-only) failed
before any T-217 line: since 31cf8ff (T-211, 0.6.82) `video.rs` used a Mutex for every build but
imported it only with `ipc`. The package has `ipc`, so no package was broken, but `just
test-features`, the one recipe that builds each feature alone, had not run for 0.6.82 .. 0.6.86.
Fixed alone in 52f01d4. The same run found a test that assumed libjpeg-turbo since 0.6.73
(T-164's sharpness pass expected a scaled JPEG decode that a build without `turbo` never makes; the
product was right), fixed in 93287eb. Every feature alone then passes; the 0.6.87 release runs
`just test-features` with the other test sets.

## How to verify
```
PARTS=clipsync just video-test
```
