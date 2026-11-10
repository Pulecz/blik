# S29 - clip_lockstep: RESULTS

**Verdict: FAIL (2026-11-10)** for both ways, on different criteria (RUN.md 1-6).
- **(a) tiles (one libmpv core per clip, kept in step by the spike):**
  - What holds: the load. 0 dropped frames at 4 and 6 tiles of 4K HEVC 10-bit, CPU 7.5-11 % of
    a core, vaapi on every core. Playing at 1x and at 0.25x stays within 1 frame (100 % of
    window frames).
  - What fails:
    - a pause or a step lands the cores 1-5 frames apart;
    - the A-B loop drifts 13 or more frames at each wrap, because every core loops on its own;
    - the 4K HDR source shown twice differs by up to 0.8 levels in a channel mean (one vaapi
      core; software decoding makes the two tiles byte-identical).
- **(b) stack (one core, the clips composed by `xstack`):**
  - What holds: in step by construction. Paused spread 0 after every op, the loop and both
    speeds exactly together.
  - What fails: the load. 46 dropped frames at 4 tiles of 4K HEVC at 36 % CPU (11 at 6 tiles,
    26-31 in the runs that read back), and no `hwdec-current` reported. Strictly, also the
    pixel bar: the two halves of the source shown twice differ by the dither pattern, which
    follows the screen position, and at the seam between the sub-pictures. Their channel
    means are equal within 0.02.
- **Both ways:** mpv's `frame-back-step` on 4K HEVC takes about 1.8 s, and a step sent before
  the last one ends is lost (5 back-steps moved 2 frames).

So neither way is built as it stands. The tiles carry the load and stay together while
playing, so what they lack is control on blik's side: a loop blik runs for all cores, a pause
that steps the laggards, queued steps. That is a follow-up spike (S29b, the owner's call).

## Where and how
- 2026-11-10 09:50-10:40, desktop (32 threads, RX 9070), mpv 0.41 / libmpv (its gpu renderer,
  libplacebo v7.360.1 in the build), bench_kit's private headless sway at DP-1's mode
  (3440x1440), no sound.
- The box: the owner's two ffmpegger encodes were paused by the owner for the runs (the
  preflight first FAILed at load 39 with them running).
  - `scripts/rig-preflight.py` CHECK ok before every batch: foreign busy cores 0.07-0.79 on the
    contenders' L3; the owner's browsers and a wine installer stayed on the other one.
  - `marker.py` free. bench_kit's own rig check refused one start (1.86 foreign cores against
    its 1.5 bar); it was retried without force.
- `python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py` (38 runs),
  and `run.py --report results/2026-11-10-s29.json`, which judges each run again from its raw
  lines.
- The clips, made by run.py from `testsrc2` with noise and a sideways scroll, 10 s, frame
  numbers in a top band:
  - 1080p60 H.264, the source at CRF 15 (100 MB) and CRFs 18-38 (27-3.4 MB);
  - 4K24 HEVC 10-bit PQ / BT.2020 with mastering metadata, the source at CRF 8 (165 MB) and
    CRFs 18-38 (57-3 MB).
  - The first noise strength gave 430-490 Mbit/s sources; it was lowered before any judged run.
- Checking the reads:
  - a band read was invalid in 0 of the judged runs' reads (0.47 % in one run drawn on libmpv's
    update flag);
  - on the paused tails of the native-step runs, the read band equals `time-pos`'s frame in
    every sample (1080p) and in 93 % (4K, where the back-steps were still running);
  - an ffmpeg decode of a 4K clip at 4.0 s reads frame 96 (24 fps).

## What the dry runs changed (before the judged matrix)
- **Drawing on libmpv's update flag** (blik's way today, `--draw update`) left a core on its
  old frame after a paused seek or step for the whole hold. For example, seek to 4.0: tile 0
  showed 240 and tile 1 still showed 183 while its `estimated-frame-number` said 240. Drawing
  every window frame (`--draw always`) shows the right frame on every tile. The judged runs
  draw every frame; two runs per format keep the finding (`*update-n2`: in the loop, 0.3 of
  window frames within 1 frame at 1080p, 0.001 at 4K).
- **Calls on the window thread:** the spike first read `estimated-frame-number` and sent
  commands synchronously, and a busy core blocked the window (13-16 window frames in 0.9 s during
  4K back-steps). Commands now go through `mpv_command_async` and `mpv_set_property_async`, and
  the position through an observed `time-pos` (blik's rule, D-243). An observed
  `estimated-frame-number` never changed from 0, so a pause snapped every core to frame 0; it is
  not used.
- **Steps:** ezcomp's step (an exact seek into the middle of frame k+1) does not show the new
  frame while paused. In 5 forward steps of 0.5 s each the picture stayed on 240 for 2.5 s,
  while `time-pos` moved. So every `*-n*` run's step check (criterion 2) is void, and steps are
  judged on the `*native-n2` runs (`frame-step` / `frame-back-step`). The same exact seek is the
  spike's pause snap, which explains part of the tiles' paused spreads.

## Numbers
Criterion by criterion (way (a): best of `--sync none` / `--sync speed`).
1. Paused spread (frames between the furthest two tiles in an op's last 0.3 s; max over ops):
   - tiles: 1 or 2 at 2 tiles, 2-5 at 4 and 6 tiles, 57 once (`1080h264-tilespeed-n6`);
   - with native steps (2 tiles): 1 after back-steps and at the end (1080p), 1 after the pause
     and two back-steps (4K);
   - stack: 0 in every run.
   - Way (a) FAIL; way (b) PASS.
2. Steps (native, 2 tiles), the reference's frames after seek to 4.0, 5 steps on, 5 back:
   - 1080p, both ways: 240, 241 .. 245, 244 .. 240. Exact.
   - 4K, tiles: 96, 97 .. 101, then 101, 100, 100, 99, 99.
   - 4K, stack: 96, 97 .. 101, then 101, 101, 100, 100, 100.
   - The forward steps land within a window frame or two (40-50 ms). A 4K back-step's result
     came 0.88 s into the next 0.9 s hold, so about 1.8 s, and the command sent meanwhile was
     dropped.
   - Both ways FAIL at 4K.
3. Playing (share of window frames with the tiles within 1 frame; the most apart):
   - 1x play and 0.25x, every run of both ways: 1.0. Tiles at most 1 apart, the stack 0.
   - The A-B loop (2-6 s, two wraps, measured round the loop):
     - tiles: 1080p 0.028-1.0 with `none` (1.0 at 2 tiles only), 0.75-0.97 with `speed`; 4K
       0.001-0.36; up to 118 frames apart. After one wrap at 1080p, tile 3 was 13 frames ahead
       of tile 0 (129 against 142);
     - stack: 1.0, 0 apart, in every run.
   - Way (a) FAIL; way (b) PASS.
4. The source shown twice, paused at 4.0 (bytes more than 1 apart; most apart; mean
   difference; channel means):
   - tiles 1080p: max 1, mean 0.0 (PASS);
   - tiles 4K HDR: max 36, mean 0.30; channel means tile 0 [118.87, 134.28, 147.08] against
     tile 1 [119.34, 133.95, 147.45] (FAIL). The variants, each run once:
     - `dither-depth=no`: mean 0.29, the same;
     - `tone-mapping=clip`: mean 0.29;
     - `hdr-peak-decay-rate=0` with the scene thresholds 0: mean 0.30;
     - `target-peak=203`: mean 0.30;
     - `hwdec=no`: 0 bytes apart, max 0. Its means [119.32, 133.99, 147.38] match the vaapi
       tile 1, so the vaapi tile 0 is the one that differs (cause UNVERIFIED; the libmpv
       log shows the gpu renderer with a fixed peak, `sig_peak = 4.926108`);
   - stack 1080p: max 33, mean 0.14; 4K: max 91, mean 0.17. With `dither-depth=no` the 4K
     stack had 573 pixels more than 1 apart and a mean of 0.014: the dither follows the screen
     position (`gl_FragCoord` in the shader), and the few large ones sit at the seam. Channel
     means equal within 0.02.
   - Both FAIL the bar as written. The stack's tone-map is one for both, but the bar did not
     separate dither from colour.
5. Drops with nothing read back (`frame-drop-count`; decoder drops and delayed frames 0 on the
   tiles; the stack does not report decoder drops):
   - 4 tiles of 4K: tiles 0, 0, 0, 0 (CPU 7.5 %, RSS 654 MB); stack 46 (CPU 36 %, RSS
     1327 MB);
   - 6 tiles of 4K: tiles all 0 (CPU 11 %, RSS 854 MB); stack 11 (CPU 54 %, RSS 1714 MB);
   - 6 tiles of 1080p: tiles 0 (14 %, 418 MB); stack 0 (27 %, 538 MB).
   - The runs that read back drop 0-1 per tile on the tiles; the stack drops 26 (4K, 6 tiles)
     and 31 (4K source twice).
   - Way (a) PASS; way (b) FAIL.
6. Invalid reads: 0 in every judged run (0.47 % in `1080h264-tilesupdate-n2`). Both PASS.

hwdec: vaapi on every tile core; the stack's core reports no `hwdec-current` ("null"). Its CPU
rises with the composed size (4K: 18 % at 2 tiles, 36-39 % at 4, 54-62 % at 6), which points
at copies and software composition (UNVERIFIED: no log of its decode path was taken).

Raw: `results/2026-11-10-s29.json` (one object per run, as judged at the run). The per-frame
lines were in bench/scratch/s29/runs (scratch, not kept).

## What it means for T-216 .. T-219 (lifted, not promoted)
- Draw every window frame while comparing; libmpv's update flag misses the frame after a
  paused seek or step when several cores share the window. A single core was not tested.
- Keep every core call off the window thread (async commands, observed `time-pos`).
- The tiles' decoding and drawing carry 6 x 4K HEVC 10-bit without a drop. What is unproven is
  holding several cores on one frame:
  - a loop run by blik (pause every core at B, seek all to A, resume together once every core
    shows A) in place of mpv's per-core `ab-loop`;
  - a pause that steps the cores behind the furthest one forward with native `frame-step`, in
    place of an exact seek;
  - steps queued until the last one shows, with the 4K back-step's ~1.8 s on screen as a
    "stepping" state;
  - 4K HDR: why one vaapi core's colours differ, or software decoding of HDR compare clips
    (its CPU unmeasured).
- `xstack` keeps every tile together for free, and it holds 1080p (6 tiles, 27 % CPU, 0 drops).
  So it stays an option only for 1080p, or for 2 tiles of 4K. Not tested: the stack on the GPU.
  The graph here stacked full-size frames with the CPU's `xstack`, no scale first; ffmpeg 9
  also has `xstack_vaapi` (UNVERIFIED inside mpv's `lavfi-complex` with hardware frames).
