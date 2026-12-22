# 0316 - the mpv investigation: the black tiles and the 200 ms start (T-256)

- **Date:** 2026-11-13
- **Commits:** (this); the experiments on the branch `spike/t256` (91a6328, c9cd5fb), never merged
- **Tier:** 2
- **Decisions:** D-305 (a core's texture before libmpv's first frame; a plain tile's first frame
  taken undrawn), D-243 (the window thread never waits on libmpv's core)
- **Done when:** T-256 (R2 of this plan, ruled by its approval): (a) the break's cause and the
  wait's cause each named with evidence, or UNVERIFIED with what was ruled out; (b) every plain
  tile lit in `onetile` (N=20), `ctltiles`, `tilechurn`; `onetile`'s first frame on the screen at
  most 50 ms after the view tiles' (0.032 s, journal 0315); the order check replaced by a check on
  the named cause; (c) the owner's hNN on the package: 4 of 4 plays fine.
- **Status:** done; (c) the owner's h135 on 0.6.92: 4 of 4 plays fine.
- **Tag:** v0.6.92

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
0.6.90 fixed the media library organizer's black tiles by never drawing a plain tile before mpv
reported its video's shape (journal 0314), without knowing why the earlier draw broke the tile.
The owner: "This is concerning. Keep the whole mpv investigation as a task." T-256 asked two
whys: why the tile went black for good, and why every plain tile's first frame came about 200 ms
after mpv's `VO:` line.

Both are now placed. **The wait** is a circle of three waits, read in mpv 0.41.0's source and
confirmed on the rig. **The break** is one thing blik did, turned on and off alone on the rig: it
resized a plain tile's texture in place before libmpv's first frame. Not every such resize breaks:
view tiles that did it on 0.6.91 stayed lit, so the trigger needs something more. What that is, and
why libmpv or the GPU driver then draws only black, is not pinned (T-258). The fix removes both
causes inside `Video`, so the view tiles and the collage cells are covered as well as the plain
tiles. A plain tile's first frame now reaches the screen in 0.077 s (median of 20) against 0.278 s
on 0.6.91.

## Concepts explained
- **The wait, a circle of three waits.** (1) After a file starts, mpv's core thread waits until
  the video output has shown the first frame (`vo_wait_frame`, player/video.c:1284-1289,
  video/out/vo.c:892-899). (2) The video output, libmpv's `vo_libmpv`, waits up to 200 ms for blik
  to render that frame (`flip_page`, vo_libmpv.c:504-520), then logs "not being called or stuck"
  and goes on. (3) blik's plain tile rendered only once the shape (`video-params/aspect`) reached
  it, and libmpv delivers property changes from the core thread (`mp_wait_events`, playloop.c:55;
  client.c:1669-1705), which is waiting in (1). So each start waited out the 200 ms timeout. The
  rig: on 0.6.91's path the log says "stuck" in 15 of 15 runs, and the shape arrives 0-1 ms after
  mpv's "first video frame after restart shown".
- **Taking a frame without drawing it.** libmpv's render call accepts
  `MPV_RENDER_PARAM_SKIP_RENDERING`: the waiting frame is taken (so (2) and then (1) end at once)
  but nothing is drawn, and the frame stays libmpv's current one. The tile's texture, made a
  millisecond later at the shape's size, draws that same frame. Nothing is drawn at a guessed
  size, and no frame is lost.
- **Resizing a texture in place.** eframe 0.36.2 cannot free a texture once it is registered for
  egui, so blik resizes a video's texture by reallocating its storage (`glTexImage2D` on the same
  texture, attached to the same framebuffer). After libmpv's first frame that is fine: tilechurn
  reshapes tiles many times a run and stays lit. Before it, a plain tile went black for good. The
  fix makes a new texture and framebuffer for a size change before the first frame. The old texture
  shrinks to one pixel, and only its name stays registered, as a closed tile's does.

## Key files walked
- `crates/blik/src/video.rs` - `target_step` (NEW, with its unit test): create, keep, resize, or
  replace before the first frame. `retire` (NEW): `close`'s old shrink, shared. `take_hidden_frame`
  (NEW): the undrawn take. `had_frame`: set by a render that drew a new frame or by the take.
  A replacement writes `blik: render WxH new texture before the first frame` to the core's log.
- `crates/blik/src/video_tiles.rs` - the plain tile: the texture once the shape is known, and
  until then `take_hidden_frame`.
- `crates/blik/src/main.rs` - the view path's comment notes T-256's finding; whether it was
  H-112's cause is not pinned (no code change).
- `scripts/video-test.py` - `onetile` times the first frame on the screen from the loadlist,
  5 ms apart (`mapped_rect` NEW waits for sway's map), and checks its median against 0.082 s.
  `render_notes` reads `realloc_before_vo`. `no_early_realloc_check` replaces
  `first_frame_check` (the order check) in `ctltiles` and `tilechurn`, and `onetile`'s own check
  likewise.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** for a plain tile, the trigger is the in-place resize before libmpv's first frame.
  Measured on one rig (RX 9070 XT, radeonsi, Mesa 26.2.7, vaapi): 49 of 49 plain-tile logs with two
  sizes before `VO:` were dark, 86 of 86 with one or none lit, and the 0.6.89 path with a new
  texture per size lit 15 of 15. The resize alone is not enough: in this morning's 0.6.91 viewvideo
  run, view tiles t11v and t21v resized in place before `VO:` and stayed lit (shots 1.0; blik's own
  sample 0.32 there is the portrait clip's letterbox in a wide cell). D-305 makes a new texture in
  both paths, so the fix does not depend on the missing part. **Would break if:** another GPU or
  driver breaks on a case D-305 does not cover (the owner's h135 runs the owner's desktop). **DESIGN
  bet:** D-305.
- **Assumed:** `had_frame` (libmpv handed the core a frame) comes after mpv's video reconfig: a
  frame can only be drawn after the reconfig. A new size between the reconfig and the first frame
  also gets a new texture, at the cost of one more name.
- **Not pinned:** what else the trigger needs, and why libmpv then draws black. Ruled out on the
  rig: a GL error (none before or after), a bound unpack buffer (none), an incomplete framebuffer
  (complete), libmpv's own render calls before `VO:` (a variant that made none was dark 15 of 15),
  keep-open, blik's pixel reads, the `hwdec-current` and OSC observes. Next leads in T-258: an
  apitrace of a dark run, a second GPU.
- **Assumed:** the core-side link that holds the shape is (1). The source shows it and the rig
  agrees (the shape arrives right after "first video frame ... shown" in every log). Two other
  links were tested and ruled out: blik's `hwdec-current` observe (`noinfo`, still 0.263 s) and
  the OSC (`noosc`, 0.268 s). A third, the window title on an audio reconfig, cannot apply: the
  test clip has no audio.

## Results (2026-11-13, desktop's headless rig)
The spike build (`spike/t256`, `BLIK_T256=<switches>`), `PARTS=onetile ONETILE_RUNS=10` (+5 list
runs), first frame on the screen from the loadlist (median), lit:
- `gate` (0.6.90 / 0.6.91): 0.278 s, lit 15 of 15, "stuck" in 15 of 15 logs.
- `old` (0.6.89: drawn at once at the guess, from the idle core): dark 10 of 10, list runs dark
  in blik's samples 5 of 5.
- `old,role` (keep-open always): dark 10 of 10. `old,nolit` (no pixel read before the shape):
  dark 10 of 10 (round 1).
- `idleskip` (drawn at once, never before the core has a file): 0.074 s and lit when one size came
  before `VO:`, dark in 4 list runs where two did.
- `frameflag` (first draw on libmpv's first frame, at the guess): 0.081 s, lit 15 of 15.
- `skip` (the shape first, the frame before it taken undrawn): 0.074 s, lit 15 of 15.
- `noinfo` (no `i`-overlay observes): 0.263 s. `noosc` (osc=no): 0.268 s.
- `old,preskip` (sizes made, no libmpv draw before the shape): dark 15 of 15.
- `old,freshtex` (`old` with a new texture per size): 0.083 s, lit 15 of 15.
- Instrumented `old`, 3 runs: the in-place resize gave no GL error before or after, no unpack
  buffer bound, a complete framebuffer, the texture at the new size.

The fix (main, `just bench-build`), `PARTS=onetile ONETILE_RUNS=20`: 5 of 5 checks PASS; lit 20 of
20 and the list runs 10 of 10; no texture reallocated before `VO:`; first frame median 0.077 s
(0.066-0.085), bar 0.082 s.

The fix, `PARTS=ctltiles,tilechurn,tiles,tilesock,viewtile,redraw,viewvideo` (4 rigs): 99 of 100
checks PASS, among them `no_early_realloc_check` in ctltiles and tilechurn. viewvideo's plain tiles
now start in 0.078 s (0.270 s on 0.6.90, journal 0315), the undrawn take in 30 of 30, no "stuck"
at a start (the 21 left all come about 12.5 s in, at close). Ten view tiles took the new-texture
path. The one FAIL: in pair 1, the view tile on the 1080p60 H.264 clip dropped 72 frames in 10 s,
while the plain tiles dropped 0. That tile took neither new path (one texture size, no
replacement), the other 29 view tiles dropped 0, and the run shared the box with a browser using
about two cores. viewvideo alone again (11:52, 268 s): 6 of 6 PASS, 0 drops in every tile of
both kinds, the first frame median view 0.030 s, plain 0.081 s, CPU view 7.9 %, plain 7.4 %.

- A list run's loadlist goes out before the tiles window has mapped (only the one-clip runs wait for
  the map), and there the log still shows "stuck" 200 ms after `VO:` with no undrawn take, plus a
  second one at 0.45 s: the window draws no frame yet, so there is nothing to take with. That
  reading is UNVERIFIED, and those runs are not timed.
- The release's suites on 0.6.92's package binary (sha256 d503b973c378c68f..., installed-test's pick
  by area, 4 rigs, 12:01): chrome 33/33 (15 s), dialog 31/31 (31 s), video 394/394 (150 s of 160).
- The owner's h135 on the installed package (/usr/bin/blik sha256 d503b973c378c68f...): 4 of 4 plays
  fine. Play 1 started three tiles; the later plays started none (the media library organizer kept
  the play). The digest shows the undrawn take in the first tile and the new-texture path in the
  second, both lit 1.00 after; one tile's single sample read 0.00 at 5.9 s, which a dark scene also
  reads (the owner saw every play fine). The many "stuck" lines come at 22-23 s, when the play
  closed.
- Open tasks after this entry: 17 (T-256 done; T-258 opened; T-144 parked).

## How to verify
```
PARTS=onetile just video-test
PARTS=ctltiles,tilechurn,tiles,tilesock,viewtile,redraw,viewvideo just video-test
cargo test -p blik target_step
```
