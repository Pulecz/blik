# S23 - keyframe_slideshow: RESULTS

**Verdict: PASS (2026-10-25)** for a libmpv core in software: on the worst S22 clip (4K HDR10
HEVC) 6 keyframes are ready in 779 ms with the grid core's options and 427 ms with thumbfast's
options on 2 decoder threads, the core's start and the load included (bar 1 s). Every clip gave 8
distinct frames. The `fast` options with 2 threads are the ones to take: faster on every clip and
at most 314 MB at its peak, where the grid core's options peak at up to 864 MB.

## Where and how
- 2026-10-25 ~03:00, desktop (32 threads), libmpv 0.41, no display (software renderer), `run.sh`
  under `busy.py` with the box free (`marker.py`: free). 5 runs per clip and mode, one process each;
  medians below. Raw lines: `results/2026-10-25.jsonl` (104 lines), table by `summary.py`.

## Numbers (ms; "6 frames" / "8 frames" = from the process's core start, load included)
| clip | mode | first | per keyframe | 6 frames | 8 frames | distinct | peak RSS MB |
|---|---|---|---|---|---|---|---|
| av1-1080p60 | plain t0 | 20 | 14 | 100 | 128 | 8 | 158 |
| av1-1080p60 | fast t2 | 18 | 13 | 95 | 121 | 8 | 129 |
| av1-2160p60 | plain t0 | 57 | 49 | 310 | 407 | 8 | 383 |
| av1-2160p60 | fast t2 | 54 | 46 | 292 | 385 | 8 | 274 |
| h264-1080p60 | plain t0 | 27 | 9 | 80 | 96 | 8 | 197 |
| h264-1080p60 | fast t2 | 16 | 8 | 63 | 79 | 8 | 111 |
| h264-2160p30 | plain t0 | 80 | 34 | 252 | 319 | 8 | 485 |
| h264-2160p30 | fast t2 | 50 | 35 | 229 | 300 | 8 | 195 |
| hdr10-hevc-2160p30 | plain t0 | 102 | 102 | 779 | 985 | 8 | 864 |
| hdr10-hevc-2160p30 | fast t2 | 69 | 70 | 427 | 566 | 8 | 314 |
| hevc-1080p60 | plain t0 | 27 | 30 | 183 | 244 | 8 | 214 |
| hevc-1080p60 | fast t2 | 19 | 17 | 114 | 148 | 8 | 120 |
| hevc-2160p60 | plain t0 | 70 | 78 | 456 | 613 | 8 | 603 |
| hevc-2160p60 | fast t2 | 53 | 58 | 361 | 478 | 8 | 232 |
| hlg-hevc-1080p60 | plain t0 | 37 | 33 | 200 | 267 | 8 | 281 |
| hlg-hevc-1080p60 | fast t2 | 25 | 19 | 128 | 165 | 8 | 141 |

The core itself starts in 3.5-3.7 ms. A probe on hevc-2160p60 (fast): 2 threads 463 ms for 8
frames at 238 MB, 4 threads 506 ms at 294 MB, libmpv's default (one per core here) 496 ms at 610
MB. One keyframe gains nothing from many frame threads; each thread holds its own 4K frames.

## S17's libav tool beside it: not comparable
`video-preview preview CLIP 256 256` (S17's keyframe preview, 9 frames, one decoder thread) took
1.0 s (AV1 1080p) to 23.5 s (HDR10 HEVC 4K) on these clips and reported 15 distinct frames of the
9 it decodes, so its measure does not hold on these MKV files (S17 measured 20-412 ms on its own
clips, 2026-10-11). The cause is UNVERIFIED and not chased: blik does not link libav (D-142, +23
ms on every start, S17), so the libmpv core is the path a slideshow would use.

## Decision
- A keyframe slideshow in a grid cell is feasible on blik's own grid core; a feature row needs the
  owner's ruling on when it runs (hover, selection), how many frames and how often they change.
- Take thumbfast's options and 2 decoder threads for any core that gathers keyframes.

## Gotchas found
- **The grid's core runs libmpv's default decoder threads** (`ThumbCore` sets no
  `vd-lavc-threads`): on 4K HEVC the core peaked at 603-864 MB over 8 seeks in this run, and blik
  has 6 grid workers by default (`DEFAULT_THUMB_WORKERS`). What the grid itself peaks at (one
  keyframe per file) is UNVERIFIED: T-138.
- `start=N%` on `loadfile` and `seek P absolute-percent+keyframes` need no duration up front.

## Follow-ups folded elsewhere
- D-201 (the verdict and the options), TASKS T-125 done -> journal 0182, T-138 (the grid core's
  threads and memory), spikes/README row S23.

## Long files (2026-12-22, for T-498; B-102)
The same tool on ten-minute files and a file without an index (`long.sh`), `fast`, 2 threads, 384 px, 3 runs each:

| file | first (load included) | a seek, median | range | over 150 ms |
|---|---|---|---|---|
| H.264 1080p60, 10 min, MKV | 24 ms | 9.4 | 8.8 to 26.2 | 0 of 21 |
| the same, MP4 | 26 | 10.0 | 8.7 to 16.6 | 0 of 21 |
| the same, TS (no index) | 65 | 129.3 | 42.7 to 183.6 | 5 of 21 |
| HDR10 HEVC 4K, 5 min, MKV | 158 | 82.1 | 72.9 to 292.7 | 4 of 21 |

A long file costs no more than a short one when it has an index; the length does not matter, the index does. The
4K file's slow seeks are the first ones after the load. Decision for T-498: a core of its own per shown video, kept
while the video shows; the plate has its time at once and the frame comes into it.
"distinct" is 2 and 4 here because the clip repeats: the eight places fall on as many different pictures of it.
