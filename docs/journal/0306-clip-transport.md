# 0306 - Clip screens: one transport for every tile, through a barrier on drawn frames

- **Date:** 2026-11-11
- **Commits:** 52f01d4 (the video-only build, broken since 0.6.82), 93287eb (a test without
  `turbo`), 7b3599c (the transport, the part), 899b349 (the fleet's FAIL numbers), fbbd81c (`{` `}`),
  d8587d0 (the part's bugs), 92c9513 (tiles on whole pixels), 5050a89 (one tone-map), f8e6372 (the
  dither bound, T-245); (this) the results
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

## Results (2026-11-11)
`PARTS=clipsync` on testpc through the fleet wrapper, 640x360 band clips (a source, a CRF 35 encode,
an HDR clip twice on screen 1; the source twice on screen 2):
- 0.6.86's package binary: 1 of 10 checks, the part stopped at the loop (no transport): it fails
  without T-217, as it must.
- The final build (f8e6372): 14/14 in 13 s. The start, a pause, five `.`, five `,`, Right, the
  socket's seek 2 s and its steps: every tile's band on the frame blik names, spread 0. Playing, at
  0.25x and through three loop wraps: every capture within 1 frame, worst 0; each wrap from A at
  spread 0. A paused screen comes back paused on its frame, a playing one playing.
- Drops (D-296, reported): 0 on every core and every op, with `framedrop=no` (27 ops) and with
  `vo`. At 640x360 that says nothing about 6 x 4K (S29c's load); the owner's package test plays
  real clips.

The first runs found five things, two of them blik's:
- **`{` and `}` never reached blik** (fbbd81c). egui sends shift+[ as `OpenCurlyBracket`, and blik's
  key map had no arm for it, so on any video those mpv speed keys did nothing since videos took mpv's
  keys (T-194).
- **Video tiles were drawn a fraction of a pixel off** (92c9513). blik printed the tile rects
  rounded, but the layout's rects are fractional; each tile's picture was made at the rounded size
  and then stretched into the fractional rect, so egui resampled every tile, slightly differently per
  column. Two tiles of one HDR clip came out 23 levels apart at every vertical edge, while mpv's own
  renders of both were byte-identical (asked through the socket: `screenshot-to-file` of the decoded
  frame and of the render at the tile's size). Ruled out first: mpv's shader cache, the decoder
  switch, the tone-map. Since the tiles window (0.6.58) every tile was a little soft. Now each rect is
  snapped to whole pixels and the picture is drawn 1:1.
- **The clip cores lacked S29b's tone-map settings** (5050a89): `hdr-compute-peak=no` and
  `tone-mapping=bt.2390`, which D-292's "byte-identical in software" was measured with.
- Three bugs in the part itself (d8587d0): the HDR clip was not tagged PQ (libx264 ignores
  `-color_trc` given on the command line; `setparams` in the filter chain works), the compare read
  the label plates, and the drops line was split at the wrong colon.
- On screen, two places never read byte-identical: eframe dithers every painted pixel by its
  position (its default, blik never set it), up to 1 level. The HDR line reads "within 1" for that
  reason; vaapi's gap was 47 (S29b), so 1 still tells software from hardware. Whether blik should
  dither pictures at all is T-245.
- The fleet wrapper brought back no FAIL numbers; it now fetches the suites' output (899b349).

## A build nobody ran
Building this with `video` and without `ipc` (the transport's socket half is `ipc`-only) failed
before any T-217 line: since 31cf8ff (T-211, 0.6.82) `video.rs` used a Mutex for every build but
imported it only with `ipc`. The package has `ipc`, so no package was broken, but `just
test-features`, the one recipe that builds each feature alone, had not run for 0.6.82 .. 0.6.86.
Fixed alone in 52f01d4. The same run found a test that assumed libjpeg-turbo since 0.6.73
(T-164's sharpness pass expected a scaled JPEG decode that a build without `turbo` never makes; the
product was right), fixed in 93287eb. Every feature alone then passes; the 0.6.87 release runs
`just test-features` with the other test sets.

## The way back, after h129 (2026-11-11)
The owner's package test of 0.6.87 (h129, step 2c) answered no to "back on screen 1, still
stopped on the frame you left": the tiles showed their first frame and walked to the one left
before they stopped. Both halves of the barrier did what they were built for, and that was the
fault: a core given its file again opens it at frame 0 and draws it, and the barrier then walked
it forward one single step at a time when the frame was within 30, every step drawn. The barrier
waited for the right frame before letting the tiles play, but never hid what they drew on the way.
Now, while a screen is being shown (opened, changed or returned to), its tiles draw no picture
until every tile has drawn the screen's frame; their plates stay. And a screen being shown seeks
each core straight to its frame instead of stepping, since with the tiles black each step would
only be one more wait. `PARTS=clipsync` grabs the window over and over from the key to the show
line, and every tile band it reads there must be the frame the screen goes to, paused and playing.
h129 otherwise passed by the owner's eye: paused in step, steps in step, one zoom, the flash; its
`=` was never pressed (the pick had not been explained; h130 says what y and = record). From
0.6.88 the package and its hNN.sh go to the owner at once, the suites alongside (D-297).
The owner's package test of 0.6.88 (h130): the way back shows only the frame left, paused and
playing (black for a moment, never 0 or a run up to it); y and = said picked: CRF 45 and
picked: same on the plate, both counted in blik's output.
On testpc (4cb0d22, ff85b07's test fixes): clipsync and clippick 23/23; the 0.6.87 package fails
the playing return (frames 0 and 1 drawn on the way to 62). Its paused return passed on 0.6.87 by
timing: a seek of 48 frames left frame 0 on screen for less than one capture there.
The same suite run found two test bugs, fixed in ff85b07: clippick sent one q too many after its
last tile closed, and the SDR pair's bound left out eframe's dither (S29b's 1 plus 1).

## How to verify
```
PARTS=clipsync just video-test
```
