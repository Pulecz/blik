# S29c - clip_resume: RESULTS

**Verdict: FAIL (2026-11-11)** on criterion 1 (RUN.md): no config has an arm with 0 dropped frames
on every core. Criterion 2 (S29b's 1-3) holds in every `--read bars` run but the decoder queue's.
The 18 runs took 865 s on desktop's RX 9070, the headless rig, the owner's encodes paused
(`ps -o stat=,comm= -C ffmpeg`: `Tl+` before, at each stage and after); results/2026-11-11-s29c.json,
the dry run results/2026-11-11-dry.json. `python -I spikes/clip_resume/run.py --report
spikes/clip_resume/results/2026-11-11-s29c.json` prints the scores and this verdict.

## The drops, per core, summed per rise over the marks at every op and wrap
| config | arm | 4 tiles, `none` | 6 tiles, `none` | 6 tiles, `bars` | criteria 1-3 (`bars`) |
|---|---|---|---|---|---|
| h (4K HDR, `hwdec=no`) | base | 9 9 7 4 | 9 5 3 5 6 4 | 1 1 1 1 1 1 | hold |
| s4 (4K SDR, vaapi) | base | 25 25 25 26 | 124 129 129 129 125 130 | 1 2 2 2 3 3 | hold |
| s4 | queue | 264 264 263 263 | 288 .. 311 | 345 .. 351 | FAIL: the loop 12.9 % within 1 frame |
| s4 | stagger | 7 5 5 5 | 51 .. 54 | 4 6 6 6 6 4 | hold |
| s4 | nodrop | 7 5 5 5 | 10 7 5 5 5 5 | 3 3 3 3 2 2 | hold |
| s1 (1080p, vaapi) | base | 0 0 0 0 | 1 2 3 3 2 2 | 0 1 1 1 1 1 | hold |

The late frames (`vo-delayed-frame-count`) and the decoder's drops (`decoder-frame-drop-count`)
are 0 on every core of every run. Every barrier was met (the slowest a 4K back-step, 3.2 s); every
paused op ends at spread 0 in every `bars` run.

## Where the drops fall
A mark is taken at each op and wrap; the rise up to a mark belongs to the stretch it closes. Per run,
summed over the cores:
| run | the start (before the first op) | playing | at ops and resumes |
|---|---|---|---|
| h-base-n6-bars | 6 | 0 | 0 |
| s1-base-n6-bars | 4 | 0 | 1 |
| s4-base-n6-bars | 6 | 0 | 7 (1 at a back-step, the rest at loop-wrap resumes) |
| s4-nodrop-n6-bars | 6 | 0 | 10 |
| s4-base-n6-none | 0 | 727 | 39 |
| s4-nodrop-n6-none | 6 | 21 | 10 |
| s4-stagger-n6-none | 6 | 282 | 26 |
| h-base-n6-none | 2 | 10 | 20 |
| s1-base-n6-none | 5 | 8 | 0 |

- **With the barrier T-217 would build** (`bars`: an op is done when every tile shows the frame, read
  from its band): h and s1 drop only at the start, while the cores load and before the first op,
  then 0 through the pause, the seek, ten steps, three wraps and 0.25x. s4 adds 1-2 a core at the
  loop wraps' resumes and 1 at a back-step.
- **`--read none` is a weaker barrier than T-217's:** with no band to read, the spike counts an op
  done once each core *reports* the target position (main.rs `drive`), before the frame is decoded
  and drawn, and resumes the cores cold. Its drops are therefore not T-217's. RUN.md's criterion 1
  named `none` to keep the read-backs' GPU load out of the count (S29b's criterion 5); the read-backs
  turned out to lower the drops instead.
- **The `none` runs drop while playing at 4K SDR on vaapi** (727 over 6 tiles in base, 21 with
  `framedrop=no`), where the `bars` runs drop none. Cause UNVERIFIED. The suspect is the headless rig:
  the window loop runs unthrottled, 80-190 window frames a second with no vsync (s4-base-n6-none 111,
  -bars 136), so libmpv's frame timing is fed swaps at an uneven rate and mpv's `framedrop=vo` drops.
  S29 measured 0 drops for 6 x 4K 10-bit HEVC on vaapi on the same rig. `framedrop=no` still counts a
  few, likely frames replaced before blik drew them (UNVERIFIED from mpv's source).

## The arms
- **queue** (`vd-queue-enable=yes`): hundreds of drops a core and the loop out of step (12.9 % of
  window frames within 1 frame). mpv's manual says the queue "should not be used with hardware
  decoding"; measured so. Rejected.
- **stagger** (core k unpaused k/n of a 60 Hz frame after core 0): fewer than base without reads at 4
  tiles (5-7 against 25), more at 6 tiles with reads (4-6 against 1-3). No gain worth its code.
- **nodrop** (`framedrop=no`): the fewest without reads (5-10 a core at 6 tiles against 124-130),
  criteria 1-3 held. A frame that is late shows late instead of being skipped, which a compare by eye
  wants. Taken for T-217's clip screens (D-296).
- s1's baseline dropped, and RUN.md runs "its winning s4 arm" on s1 next; no s4 arm met criterion 1,
  so there was no winner to run, and the verdict cannot change.

## Reported
- Time to show (`bars`, 6 tiles): a pause 0.15 s; a seek 0.29 s (h), 0.37 s (s4), 0.80 s (s1); a step
  forward 10-61 ms; a step back 0.9-1.0 s (h), 1.9-3.2 s (s4 on vaapi), 1.0-1.1 s (s1); a wrap
  0.29-0.50 s (the queue 0.51-0.67 s).
- CPU (% of one core): h 541 (4 tiles) to 792 (6); s4 7-14; s1 10-17. RSS peak: h 3.3 / 4.9 GB, s4
  0.66 / 0.88 GB, s1 0.35 / 0.42 GB. `hwdec-current`: `no` for h, `vaapi` for s4 and s1.
- The 4K SDR ladder (`run.py --clips`, S29's picture and bars, x265 ultrafast 8-bit) is 24 fps, as
  S29's 10-bit ladder; the frame rate does not explain its drops.

## What T-217 takes (D-296, the owner's ruling of 2026-11-11)
- The barrier waits until every tile has drawn the target frame (blik knows: the core's update
  flag, then its render), never on the reported position alone.
- `framedrop=no` on clip screens' cores.
- One resume for every core in one window frame (no stagger), no decoder queue.
- T-217's own part `clipsync` reads the drops per op from blik itself, on blik's draw path, with and
  without `framedrop=no`; the owner's package test shows whether a hitch is visible.
