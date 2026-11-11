# S29b - clip_barrier: RUN

**Status (2026-11-11):** written before the first run (the criterion below is fixed before any
number is read).

**Risk (T-220, D-266, DESIGN 27):** S29 (spikes/clip_lockstep) found that one libmpv core per
clip carries 6 x 4K with 0 drops and plays within 1 frame, but every op that each core does on
its own leaves them apart: a pause or a step 1-5 frames, the A-B loop 13 or more frames at each
wrap, a back-step sent before the last one ends is lost. S29b asks whether blik, in control of
every op, holds the tiles on one frame. The same window, cores, clips and band reads as S29
(its RUN.md), the tiles way only, with these changes:
- **A barrier after every paused op.** The next op waits until every tile's read band shows
  the op's target frame (or 6 s pass); the time it took is the op's time to show.
- **The pause snap by native steps.** At a pause the target is the furthest tile's frame; a
  tile behind it gets `frame-step`s, one at a time (the next sent once the last one shows),
  never an exact seek (S29: a paused exact seek into a frame's middle did not show the frame).
- **Steps queued until shown.** A step op moves every tile's target by one frame; a tile
  takes its next native `frame-step` / `frame-back-step` only once the previous one shows.
- **blik's own A-B loop.** No `ab-loop-*`: when the reference tile passes B, blik pauses every
  core, seeks each to A (exact), waits on the barrier, and resumes all in one window frame.
- **Resume together.** Play and speed ops start from a barrier and unpause every core in one
  window frame.
- **The source twice with dither off** (`dither-depth=no`), on the default decoder and on
  `hwdec=no`, for S29's 0.8-level difference on one vaapi core; with `hwdec=no` also the CPU at
  4 and 6 tiles of 4K.
- **A GPU arm of the stack** (way (b), the owner, 2026-11-10: "Yes add the xstack test"):
  `hwdec=vaapi`, each clip scaled to its tile on the GPU (`scale_vaapi`), then `xstack_vaapi`,
  in mpv's `lavfi-complex`; its drops, CPU and `hwdec-current` at 4 and 6 tiles of 4K, or the
  reason mpv refuses hardware frames there.

**The timeline** (every tiles run): the start (every core drawn, every band reads); paused 0.6
s; play 3 s; pause (snap); seek to 4.0; 5 x step forward; 5 x step back; the loop 2-6 s for two
wraps; pause (snap); speed 0.25 played 3 s; pause (snap). A paused op is judged on 0.3 s after
its barrier; a playing op from 0.2 s in; a wrap's barrier is not judged as playing.

**Criterion (written before the run).** S29b PASSes when all of these hold, at 2, 4 and 6
tiles, in both formats (1080p60 H.264, 4K24 HEVC 10-bit PQ):
1. every paused op: every tile shows the same frame (spread 0 on the read bands) in its judged
   0.3 s, and the barrier is met within 6 s;
2. the steps move every tile by exactly 1 frame each, forward and back (the reference's band
   reads base + k, then base + 5 - k);
3. playing, at 0.25x and in the loop over two wraps: at least 95 % of window frames have the
   tiles within 1 frame and none more than 1 apart (round the loop), and each wrap resumes
   from spread 0;
4. the source shown twice with dither off: no byte more than 1 apart while paused at 4.0, on
   at least one of the two decoders (which one is reported);
5. `--read none` at 4 and 6 tiles of 4K: 0 dropped frames on every core;
6. invalid reads below 1 % of the reads.

Reported, not judged: each step's and each barrier's time to show, CPU (% of one core), RSS
peak, `hwdec-current`; `hwdec=no`'s CPU at 4 and 6 tiles of 4K. The stack's GPU arm gets its
own line (drops, CPU, hwdec, or the refusal), judged only against S29's CPU stack (46 drops at 4
x 4K): it changes nothing in the tiles' verdict.

**What runs** (from the repo root; the session runs it, the rig is headless):
```
python -I ../bench_kit/tools/marker.py
python -I scripts/rig-preflight.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/clip_barrier/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_barrier/run.py --dry
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_barrier/run.py
```
The clips are S29's (bench/scratch/s29/clips, made by spikes/clip_lockstep/run.py `--clips`).
Nothing here takes the owner's display, sound or files. Results: results/ and RESULTS.md.
