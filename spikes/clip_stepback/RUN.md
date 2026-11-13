# S31 - clip_stepback: RUN

**Status (2026-11-13):** written before the first run. The criterion below is fixed before any
number is read.

**Risk (T-259, D-306):** the clip compare steps back through mpv's `frame-back-step`. S29b
measured that at 0.7-1.1 s for 1080p and 1.3-2.3 s for 4K (DESIGN 27), against 10-56 ms for a
step forward. mpv's source (RESEARCH_libmpv.md section 8) explains the cost:
- a step back is a very exact seek at least 0.5 s back to the keyframe before, with every frame
  decoded up to the current one;
- a back-step sent while one runs is dropped.

The owner: "Fast step back spike first, if it's doable, if too complicated after release as
well". On libmpv only (D-306: no decoder of blik's own before the public release).

**The rig:** S29b's tiles (one libmpv core and render context per tile, each drawn into its own
framebuffer on eframe's glow backend), drawn every window frame. A barrier per op waits until
every tile's band shows the op's target frame, at most 8 s. The step ops are queued per tile,
one in flight. `framedrop=no`, as clip screens run (D-296).

**The arms** (`--arm`):
- `native`: `frame-back-step` (the baseline).
- `cache`: `native` plus `cache=yes`, `demuxer-max-back-bytes=1GiB`, `demuxer-seekable-cache=yes`.
- `seek`: a step back is `seek <frame / fps> absolute exact` with `hr-seek-framedrop=no`.
- `seekdrop`: `seek` with `hr-seek-framedrop=yes`. The band read shows whether a skipped
  non-reference frame lands on the wrong frame.
- `backward`: `play-direction=backward` at the first step back (mpv seeks exactly to the
  current time; the step waits for that seek's playback restart), then `frame-step`. A step
  forward turns the direction back first. Runs `hwdec=no` (mpv's manual: backward playback with
  hwdec "will probably exhaust all your GPU memory") with `cache=yes`.
- `ring`: the frames blik drew, kept per tile as copies of the target (`--ring 60` textures at
  the tile's size). A step inside the ring shows the kept frame and sends mpv nothing. Outside it,
  a neighbour frame is mpv's native step and anything further is one exact seek.
- `ringseek` (added 2026-11-13 after the screen set; the criterion unchanged): `ring` inside the
  ring, `seekdrop` outside it. The screen set showed `ring` sending a step back to a neighbour
  frame to the slow `frame-back-step`; this arm is the combination a clip compare would ship.

**The clips** (`run.py --clips`, synthetic, ours): S29's moving test picture with the frame
number as a barcode band, made by ffmpeg:
- 1080p60 H.264 (libx264 fast, CRF 20) and 4K30 HEVC 8-bit (libx265 ultrafast, CRF 24);
- keyframes every 2 s or every 10 s (`-g`, scene cuts off), length 3 x interval + 2 s.

`--clips` prints each clip's keyframe gaps (ffprobe) as the check that the interval holds. Every
tile of a run plays the same clip.

**The timeline** (every run; G = the keyframe interval):
1. The start.
2. `seek1` to 2.9 G, late in an interval: the costly case for a decode from the keyframe.
3. 5 x step forward.
4. 8 x step back: 5 over the frames just stepped, then 3 before seek1's frame, never drawn.
5. 3 x step forward.
6. `seek2` to 1.3 G, then play 1.5 s and pause (the snap).
7. 8 x step back over frames just played.

Each paused op is judged on 0.3 s after its barrier.

**The matrix:**
- `--set screen`: every arm on the two extremes (1080p with keyframes 2 s apart, 4K with 10 s)
  at 1 and 4 tiles (24 runs).
- `--set full`: each arm the screen leaves within 2x of the bar, on 2 formats x 2 intervals x 1,
  4 and 6 tiles (12 runs per arm).
- After the screen set (2026-11-13, laptop): no arm was within 2x of the bar on both the median
  and the slowest step back, so no arm can PASS. The full set then runs `ringseek` and `seekdrop`
  (the shipped compare's step back, DESIGN 27) for the caveat's numbers per clip and tile count.

**Criterion (written before the run).** An arm PASSes when all of these hold in every run of
`--set full`:
1. every step's barrier is met;
2. every step lands on its frame: the reference tile's band reads seek1 + k after step forward k,
   then one less per step back, and pause - k after step back k;
3. after each step every tile shows the same frame (spread 0 over the judged 0.3 s);
4. the step back is as fast as the step forward:
   - the median step-back time (send to every tile showing it) is at most 1.25 x the run's
     median step-forward time;
   - the slowest step back is at most 1.25 x the slowest step forward.

Reported, not judged:
- the step back over frames just shown and the one before a seek's frame, each apart;
- each step's time;
- the window frame interval per phase (the ring's copies cost there);
- the ring's memory, CPU (% of one core), RSS peak, `hwdec-current` and drops.

If no arm PASSes, the best arm's step-back times per clip and tile count are the caveat that
ships (the owner: "if not possible then it's acceptable caveat"). A PASS arm goes into the clip
compare as its own TASKS row.

**What runs** (from the repo root; the session runs it, the rig is headless):
```
python -I ../bench_kit/tools/marker.py
python -I scripts/rig-preflight.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/clip_stepback/Cargo.toml
python -I spikes/clip_stepback/run.py --clips
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_stepback/run.py --dry
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_stepback/run.py --set screen
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_stepback/run.py --set full --arms ARM,...
```
Nothing here takes the owner's display, sound or files. Results go to results/ and RESULTS.md.
