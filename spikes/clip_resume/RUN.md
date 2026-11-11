# S29c - clip_resume: RUN

**Status (2026-11-11):** written before the first run (the criterion below is fixed before any
number is read).

**Risk (T-240, D-291, D-292, DESIGN 27):** S29b (spikes/clip_barrier, journal 0299) held the clip
tiles on one frame through every op but FAILed on drops alone: 1-2 dropped frames a core at a resume
after an exact seek (the start and each loop wrap), at 4 and 6 tiles of 4K on vaapi. Its `hwdec=no`
runs showed 0, but only as an end-of-run read, which S29b found counts only since mpv's counter last
restarted (a floor). D-292 (after T-240 was written) decodes HDR in software and keeps SDR on the
hardware decoder, so S29c measures what T-217 will ship, not 4K HDR on vaapi:
- **h:** 4K24 HEVC 10-bit PQ (S29's clips) on `hwdec=no`, as D-292 ships it;
- **s4:** 4K24 HEVC 8-bit BT.709 SDR on vaapi: a new ladder of S29's picture and bars (`run.py
  --clips`, the same filter chain and CRFs), since S29's set has no 4K SDR clip;
- **s1:** 1080p60 H.264 (S29's clips) on vaapi.

The spike is S29b's crate copied (spike to spike) with three changes: the drop marks at every op and
wrap read three counters per core, `frame-drop-count` (the VO's drops), `vo-delayed-frame-count`
(late frames) and `decoder-frame-drop-count`, each summed per rise (a fall is a restart, the new value
all new); the loop wraps three times (T-240's done-when); and `--resume stagger`.

**The arms** (on s4; h and s1 run the baseline, as D-292 ships them):
- **base:** S29b as it was: every core unpaused in one window frame after the barrier.
- **queue (a), each core decodes ahead while paused:** `vd-queue-enable=yes` (mpv 0.41's manual: the
  decoder on its own thread with a frame queue, by default at most 50 frames, 2 s, 512 MiB). The
  manual says it "should not be used with hardware decoding", so this arm may fail on vaapi by
  design; it is run because D-291 named it.
- **stagger (b):** the resume unpauses core k k/n of a 60 Hz window frame after core 0, so the
  cores' first decodes after the seek do not start at once.
- **nodrop (c):** `framedrop=no` (mpv's default is `vo`): mpv never skips a frame at the VO, so a frame
  that is late shows late instead. Every frame is shown, which is what a compare by eye needs; the
  late frames are reported (`delayed`), and criteria 1-3 judge whether the tiles stay in step.

**The timeline** (every run): S29b's, with the loop's three wraps: the start (every core drawn);
paused 0.6 s; play 3 s; pause (snap); seek to 4.0; 5 x step forward; 5 x step back; the loop 2-6 s
for three wraps; pause (snap); speed 0.25 played 3 s; pause (snap).

**The runs:** each config and arm at 4 and 6 tiles with `--read none` (the drops, as S29b's
criterion 5: no band read-backs loading the GPU), then each at 6 tiles with `--read bars` (S29b's
criteria 1-3); 18 runs.

**Criterion (written before the run).** S29c PASSes when each of h, s4 and s1 has an arm (s4 any of
its four, h and s1 the baseline) for which:
1. `--read none` at 4 and at 6 tiles: 0 dropped frames on every core, summed per rise over the marks
   at every op and wrap (the start and three loop wraps included);
2. `--read bars` at 6 tiles holds S29b's criteria 1-3: every paused op spread 0 with its barrier met
   within 6 s; five steps forward and five back move every tile by exactly one frame; playing, at
   0.25x and over the wraps, at least 95 % of window frames within 1 frame, none more, each wrap
   resuming from spread 0.

If s1's baseline drops, its winning s4 arm is run on s1 next (2 + 1 runs) before the verdict.
Reported, not judged: the late frames and the decoder's drops (per core, summed), each op's time to
show, CPU (% of one core), RSS peak, `hwdec-current`. T-217 uses the arm the verdict names (D-296).

**What runs** (from the repo root; the session runs it, the rig is headless; the owner's encodes
paused for the runs, `ps -o stat=,comm= -C ffmpeg` showing `T`):
```
python -I ../bench_kit/tools/marker.py
python -I scripts/rig-preflight.py
python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path spikes/clip_resume/Cargo.toml
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_lockstep/run.py --clips
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_resume/run.py --clips
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_resume/run.py --dry
python -I ../bench_kit/tools/busy.py -- python -I spikes/clip_resume/run.py
python -I spikes/clip_resume/run.py --report spikes/clip_resume/results/DATE-s29c.json
```
Nothing here takes the owner's display, sound or files. Results: results/ and RESULTS.md.
