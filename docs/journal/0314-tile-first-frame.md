# 0314 - a plain tile draws no frame before mpv reports its video's shape (T-221)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-226 (each tile an mpv core), D-268 (a tile keeps its last shape between files),
  D-260 (view tiles)
- **Done when:** T-221: `PARTS=arustiles` replays a media library organizer's launch and every tile is lit; the check
  FAILs on the old build and PASSes on the fix (here: the new order check, and `onetile`'s lit
  check, both FAIL on 0.6.89 and PASS on this build). T-253: the cause of the dark sample named
  (the core drew black into the tile's texture; the read was right).
- **Status:** T-221 and T-253 done; 0.6.90 TAGGED (H-133: 4 of 4 plays fine). Why libmpv breaks,
  and the ~200 ms start wait h133 measured, are T-256; a better way to play videos is T-257.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The owner, since 2026-11-10: videos from a media library organizer show broken tiles; the same videos in blik alone are
fine. h132 (four plays of one portrait HEVC clip, 720x1280 on vaapi) described it: "only few bottom
lines of video show and every few lines there is a black bar, then from 20% of the video only right
side shows the video in same line patern, the rest to top is black", 3 plays of 4. The tile logs
showed blik's own read of the tile's texture at 0.00 lit in every broken tile: the picture really
was black, so the read (T-253's worry) was right.

A tile draws its video into a texture of its own. Before this change a plain tile made that
texture at once, at a guessed shape (16:9 of the window), and mpv rendered into it before it had
opened the video. When mpv reported the video's shape, the texture changed to the clip's cell.
Run on the headless rig the way a media library organizer starts one video (`onetile`), 0.6.89 drew the tile black in 20
of 20 fresh windows. Now a plain tile makes no texture and asks mpv for no frame until mpv has
reported the video's shape. The cell stays black for that moment, and the first frame is drawn at
the cell's final size. On the same rig: 20 of 20 lit.

## Concepts explained
- **What the logs ruled out.** The owner's digests first pointed at the reshape: tiles reshaped
  1-3 ms after mpv's `VO:` line were lit, 12-24 ms black. The rig's run then broke that theory. In a
  two-file list the first clip was 16:9, the guess's own shape, so its cell never changed; it was
  black anyway. The second clip, reshaped 34 ms after its own `VO:`, was lit. What every black tile
  shares is a texture made, and rendered into by mpv, before mpv's first video config on that core.
  Why libmpv then draws black for good is not known; the fix avoids that sequence, as fdc6741 did
  for view tiles (H-112).
- **A check on the order, not the outcome.** Whether the old code lost the race depended on
  timing: on the owner's desktop 3 of 4, on the rig always, in the suite never. The new check
  in `arustiles` and `tilechurn` reads each tile's libmpv log: the tile's first `render WxH (new)`
  must come after mpv's `VO:` line. On 0.6.89 the order is fixed by the code (the texture always
  comes first), so the check FAILs on every run whatever the timing, and costs no extra seconds.
  On 0.6.90 the code fixes only "after the shape", not "after `VO:`": mpv can report the shape
  just before it prints `VO:` and sets up its video output. The rig never caught it in 30+ runs;
  h133 did, in 2 of 17 tiles (corrected 2026-11-13; T-256).

## Key files walked
- `crates/blik/src/video_tiles.rs` - the tiles' render loop: a plain tile whose `Video::aspect()` is
  None does not call `frame`; the paint already fills a cell with no texture black, and the
  aspect's property event already wakes the window.
- `scripts/video-test.py` - `render_notes` (the `VO:` time, a texture before it, the gap),
  `first_frame_check` in `arustiles` and `tilechurn`, the `onetile` part (by name only, as `load`).
- `scripts/tile-log-digest.py` - reads 0.6.89's `again` and GL-state lines (commit 0bc28ce).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a texture made before mpv's first video config is what breaks the core. **Would
  break if:** a tile goes dark with its first texture made after `VO:` (the order check passes,
  the picture does not); `onetile` and the owner's h133 watch for it. The gate does not hold the
  order every time: h133 found 2 of 17 tiles with the texture before `VO:` (closed within 1.1 s,
  no lit sample, so their picture is not known); T-256. **DESIGN bet:** D-226.
- **Assumed:** a core with no video track has nothing to draw, so a tile that never gets a shape
  loses nothing. **Would break if:** mpv draws its OSC on an audio-only file in a tile; blik sets
  no `force-window`, so libmpv makes no video output for one.
- **Assumed:** waiting for the shape costs the owner little. **Would break if:** the first frame
  comes visibly later. On the rig the texture now comes about 200 ms after `VO:` (mpv's own wait
  for a render); 0.6.89's first frame there came at the same time, black. On the owner's desktop
  the shape arrived 1-24 ms after `VO:` (h132). Measured in h133: the first frame 206-212 ms after
  `VO:` in 14 of 17 tiles, each 6-8 ms after mpv's "not being called or stuck" wait ends: mpv
  waits for blik to draw, blik waits for the shape. Not noticed by the owner; T-256.
- **Assumed:** the collage's video cells are safe. **Would break if:** a collage cell's core
  renders before its shape: its cell takes the still frame's shape, so it does not reshape; not
  measured here.

## Results (2026-11-13, desktop's headless rig)
- 0.6.89 (`/usr/bin/blik`), `PARTS=onetile,arustiles,tilechurn`, 99 s, 11/19 PASS:
  - `onetile`: 20 of 20 single-clip windows black (the clip area 3 % lit, blik's samples 0.00),
    the reshape 200-438 ms after `VO:`; in the two-file list the 16:9 clip black in 10 of 10;
  - the order check FAILed in `arustiles` (both runs) and `tilechurn`; `tilechurn`'s tile 1 also
    FAILed its lit checks (0.00 samples, 11 % on the screen).
- This build: the same parts 19/19 PASS, 100 s: `onetile` 30 of 30 lit (both files of the
  two-file list), no texture before `VO:` in any tile. `PARTS=tiles,tilesock,viewtile,redraw,
  clipsync,clipscreens` 108/108, 55 s. `just test`, `just test-minimal`, clippy both ways, zero
  warnings, `just fmt-check`.
- The 0.6.90 package (`just installed-test` on its binary, sha256 9e10dc6e47cf6fb2...): chrome 33/33,
  dialog 31/31, video 167/167 (the 18 tile parts by area, 85 s of desktop's 160), 132 s in all.
- Open tasks after this entry: 16 (15 open or waiting, T-144 parked).

## Results (2026-11-13, the owner's desktop, h133)
- `/usr/bin/blik` = the 0.6.90 build (sha256 9e10dc6e47cf6fb2...). CHECK ok: 4 of 4 plays of the
  h132 video fine. 17 tile logs: play 1 made 14 (the owner's other videos and a two-tile play
  among them), plays 2-4 one each. Every lit sample 1.00 (0.99 once), the first tile's reshape
  542x965 -> 388x690 when the second joined included.
- The first frame after mpv's `VO:` line: 206-212 ms in 14 tiles (after mpv's 200 ms wait), 4 ms
  in 1 (a 1920x1080 clip), and in 2 the `render (new)` line before `VO:`, in the same ms.
- The owner, 2026-11-13: "Keep the whole mpv investigation as a task. There must be a better way
  how to play videos faster/better then the way we are currently doing": T-256 (why, and the
  first draw built on it), T-257 (how other libmpv embedders draw, measured, a proposal).
- Open tasks after h133: 18 (17 open or waiting, T-144 parked).

## GUI KB feedback
- The lesson "A view's embedded renderer renders only once the view's own area is laid out, never
  at a fallback such as the window's size" (lessons/images-and-video.md, from blik's H-112) holds
  wider than a view: any first texture made at a guessed size before libmpv's first video config
  broke the core for good. blik's plain tiles guessed 16:9 until mpv reported the video's shape, and
  a 16:9 clip whose cell never changed went black too (blik journal 0314). The lesson's rule could
  read: make the render target and ask for the first frame only once the video's own size (mpv's
  `video-params`) and the view's area are both known; test with a one-video launch in fresh
  windows, many runs, and check the order in libmpv's log, not only lit pixels.
- a media library organizer's report (handoff round 0363): the owner, asked whether a broken tile from a media library organizer showed
  since 0.6.90: "None seen". a media library organizer has no check of its own on the `VO:` / `render WxH (new)` order
  (no a media library organizer code reads either line), so the 2 of 17 early textures change nothing at a media library organizer.

## How to verify
```
PARTS=onetile just video-test
PARTS=arustiles,tilechurn just video-test
```
