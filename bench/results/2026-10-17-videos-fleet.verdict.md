# 2026-10-17 videos-fleet - verdicts

T-130 / D-190, batch 1 (public-videos-1, 24 clips): blik 0.6.45 against mpv 0.41 `--vo=gpu
--gpu-api=opengl`, 5 pairs, run by bench_kit on each box's own screen (its handoff of
2026-10-17 19:30), judged here with `python -I bench/video-bench.py --judge <csv>` (journal
0176). The CSVs stay where the kit fetched them (on desktop, `~/tmp/bench-day-2026-10-17/<box>/...`).

Counts per clip x condition (PASS / FAIL / BOTH-DROP / REFUSED):
- z20 (writes as `toshiba`), fullscreen: 1 / 3 / 20 / 0; window: 0 / 1 / 23 / 0.
- testpc, fullscreen: 12 / 0 / 12 / 0; window: 12 / 0 / 12 / 0.
- yoga3050 (HD clips only), fullscreen: 0 / 3 / 9 / 12; window: 0 / 1 / 11 / 12.

The FAILs, all H.264 Full HD (the one codec these boxes decode in hardware):
- z20 fullscreen: granvia-snow drops 80 / 0, CPU 34.5 / 20.7 %; leningradskaya-aerial
  drops 0 / 0, CPU 19.3 / 10.2 %; supertree-night drops 47 / 0, CPU 34.2 / 19.1 %.
- z20 window: leningradskaya-aerial drops 0 / 0, CPU 20.4 / 12.9 %.
- yoga3050 fullscreen: granvia-snow drops 75 / 0, CPU 42.5 / 26.4 %; leningradskaya-aerial
  0 / 0, CPU 35.1 / 19.4 %; supertree-night 69 / 0, CPU 42.9 / 27.0 %.
- yoga3050 window: leningradskaya-aerial drops 60 / 0, CPU 32.2 / 21.1 %.
(blik / mpv; drops of 600-719 frames in 12 s; CPU in % of one core.)

Medians, blik / mpv in ms (first frame; seek to 10 s; seek to 2 s):
- z20: fullscreen 1248 / 1064; 365 / 55; 700 / 536. window 1282 / 1052; 252 / 41; 723 / 629.
- testpc: fullscreen 589 / 226; 409 / 172; 329 / 117. window 585 / 230; 409 / 172; 326 / 117.
- yoga3050: fullscreen 2345 / 2225; 67 / 36; 994 / 618. window 2555 / 2211; 34 / 28; 972 / 677.

Grid frames (blik alone): z20 23 frames, median 1848 ms, max 4232 ms; testpc 24, median
265 ms, max 819 ms; yoga3050 not run (HD-only queue).

REFUSED: yoga3050's 12 `v4k-*` clips in each condition: an i915 GPU hang in mpv itself
(rc 134 at 18 s on 4K HLG); the owner: a recorded refusal, "it's ancient cpu, good test"
(D-190 amended).

Files:
- `~/tmp/bench-day-2026-10-17/z20/video/image_viewer_organizator/bench/results/2026-10-17-toshiba-videos-{fs,win}.csv`
- `~/tmp/bench-day-2026-10-17/testpc/video/image_viewer_organizator/bench/results/2026-10-17-testpc-videos-{fs,win}.csv`
- `~/tmp/bench-day-2026-10-17/yoga3050/video-hd/image_viewer_organizator/bench/results/2026-10-17-yoga3050-videos-{fs,win}-hd.csv`
