# S16 - busy_clients: results

Verdict: FAIL

**For its lead.** Sixty hidden, busy terminal clients do not explain the DP-1 drift. They
moved blik's probe delay by +0.8 ms, a tenth of the 8-10 ms to explain. By the rule set
before the run, a failed control makes the run inconclusive, and the control did fail. The
control's failure has its own cause, below, and that cause is T-061's new lead.

## What ran (2026-10-11, headless, nothing on the owner's display)
- Four runs, 2.5 minutes each, interleaved: 0 clients, 60, 0, 60.
- Each run: blik, swayimg and qView, g80-jpeg, 15 warm runs, `--next`. Load1 at the starts:
  0.30, 2.34, 2.68, 1.83 (the runs before, with `--force`).
- Background: the owner's own unda was playing (5 % CPU), the same in all four runs.
- The 60 clients mapped every time ("60 of 60"), and none was left after a run.
- Logs: `~/tmp/s16-2026-10-11/`; CSVs and manifests in `results/`.

## Numbers (warm medians, ms; compare = `bench/compare.py`, bench_kit's rule)
| | 0 clients (r1 + r2) | 60 clients (r1 + r2) | flagged |
|---|---|---|---|
| blik probe delay | 23.6 | 24.4 | no |
| blik next image | 22.9 | 23.1 | no |
| qView next image | 29.9 | 32.5 | no |
| swayimg next image | 42.8 | 43.8 | no |
| blik window appears | 52.2 | 54.7 | no |
| qView window appears | 34.3 | 36.0 | no |

0 vs 60 clients: **PASS**, 0 of the rows flagged. The control, 0 clients r1 vs r2: **FAIL**,
blik's next image 22.0 -> 26.3 ms.

## Why the control failed: two modes, one refresh apart
blik's next image, each run sorted (ms):
- 0 clients, r1: 20.5 ... 22.2 (11 runs), 23.6, 25.7, 26.0, 26.4
- 0 clients, r2: 18.0, 22.0 ... 24.1 (6), then 26.3 ... 29.2 (8)
- 60 clients, r1: 21.6 ... 23.1 (10), 26.5 ... 29.2 (5)
- 60 clients, r2: 22.2 ... 23.1 (6), 27.1 ... 30.3 (9)

The values fall into two groups about 5 ms apart. The rig's output runs at 175 Hz, one
refresh every 5.7 ms. A next image is either on screen at one refresh or at the one after.
How many of a run's 15 land in the later group differs from run to run: 3 (or 4, with
23.6), 8, 5 and 9. The median of 15 then sits in the low group or the high one, and moves
by a whole refresh when the share crosses half. That is the control's 22.0 -> 26.3.

The DP-1 probe delay of journal 0117 has the same shape. In t060-dp1 rel-B its values are
22.6 ... 27.4 (8 runs), then 33.4 ... 39.8 (7). rel-A has more in the upper group, which
is the A vs C FAIL.

## What it means for T-061
AMENDED 2026-10-11 (journal 0122): on DP-1 the two groups are better read as runs with
short and long probe captures (each sample is a whole `grim` run, and captures slowed on
2026-10-11 while viewers drew); the headless control below is not explained that way, and
the refresh reading stands there.

- The busy-client lead is weak. Hidden clients barely touch sway's frame timing here.
- The strong lead is quantization. Every screen time the bench takes lands on a refresh.
  With n = 15 and a share near half, a median jumps by one refresh between two identical
  runs. A drift between days can be the share moving, not anything getting slower.
- This is analysable headless and offline, with no DP-1 time: per run, the two groups and
  the share, on every CSV since 2026-10-09.
- Fixes to weigh in T-061:
  - compare each group's median and the share, not one median;
  - more runs;
  - time against sway's presentation feedback rather than the probe's next sample.

## Not shown
- The owner's terminals are not these: their titles, sizes and output differ.
  A DP-1 run with the owner's desktop as it is stays the direct test (T-061, later).
- Why the share moves between runs is open.
