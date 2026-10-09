# 0109 - The probe check on DP-1: blik's start swing is gone (D-117, T-057)

- **Date:** 2026-10-09
- **Commits:** this commit (the run's CSV, manifest, packages, log, state, verdict)
- **Tier:** 2 (docs + data)
- **Decisions:** D-117 (confirmed on DP-1)
- **Done when:** (H-42) one DP-1 chunk with the probe waiting for the map shows blik's
  `set_window` near the headless 10-12 ms, with no slow runs. **Met.**

> Plain English for an owner who does not read Rust fluently.

## What ran
The `[probecheck]` run on DP-1, 08:54-09:00 on 2026-10-09, with the owner's go and the
governor at `performance`:
- rel-A's arguments with 30 warm runs (blik, swayimg, qView);
- `--cpus big`;
- the probe from 5435d68 (D-117).

The control is `[gpu]`'s gpu-auto chunk from 08:11 the same morning: the same arguments, the
same binary, the GPU at `auto`, and the old probe. 27 owner canaries were alive afterwards;
there were no invalid rows.

## Result (warm medians in ms, the interquartile range in brackets)

| | old probe (gpu-auto) | probe waits for the map |
|---|---|---|
| blik `set_window` | 98 (53-126, 18 of 30 slow) | 11 (10-13, none slow) |
| blik main() to App::new | 138 (90-166) | 38 (37-39) |
| blik window in the tree | 184.7 (71.5) | 53.4 (4.9) |
| blik image on screen | 254.2 (50.6) | 152.1 (3.8) |
| swayimg image on screen | 160.3 (8.2) | 149.1 (6.3) |
| qView image on screen | 116.2 (4.1) | 112.2 (4.2) |
| next image, blik / swayimg / qView | 28.5 / 44.0 / 29.9 | 29.2 / 44.2 / 30.2 |

- **The swing is gone on DP-1.** blik's start is the same in every run, as on the headless
  rig (journal 0108). Its spread in time-to-image fell from 50.6 to 3.8 ms.
- **DP-1 needs no extra time either.** `set_window` is 10-13 ms here, as headless.
  Journal 0105 read the ~25 ms difference between the rigs as the real output's cost; it was
  the probe on the owner's busier sway. Marked superseded there.
- **Only opens moved.** The next-image times are unchanged within 1 ms, as expected: the
  probe change touches launches only.
- **The other viewers paid too, less:** swayimg 11 ms, qView 4 ms.
- **blik now opens this photo about as fast as swayimg** (152 vs 149 ms), with qView ahead
  (112).

This is one 6-minute chunk on one set, not the baseline. The order of all twelve viewers is
T-054's to measure.

## What is next
- T-057's first half (name the step, settle placement) is done. The swing's cause was the
  probe, not placement; D-116's pinning stays as ruled.
- Its second half, a pinned reliability run that PASSes, can run now that blik has no swing.
  - The kit's compare still flags shifts smaller than a metric's spread (T-006 (2)), and
    gives the bench's start stamps no ms floor (T-006 (4)).
  - Those land first, so a PASS or FAIL means something (no display needed).
  - Then H-43, the reliability run (~40 min, its own go).
- Then T-054's baseline night.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** gpu-auto is a fair control. The binary, arguments, pinning and GPU level are
  the same, and it ran 43 minutes earlier. **Would break if:** something else changed
  between 08:11 and 08:54. The manifests list the differences (`probe` is the only intended
  one).
- **Assumed:** one set (g80-jpeg) and three viewers stand for the rest. **Would break if:**
  a viewer that maps late, or shows pixels before the tree lists it, loses time to the new
  probe. The baseline's per-viewer `probe_delta` and the calibrate screenshots would show
  it.

## How to verify
- `python -I bench/compare.py bench/results/2026-10-09-desktop-gpu-gpu-auto.csv --
  bench/results/2026-10-09-desktop-probecheck-pc.csv --controls swayimg,qview`: 16 rows
  flagged (blik's opens and start stamps among them); the rig differences list `probe`,
  which only the new manifest has. The start / end captures (`gpu` level and clock) are
  left out of that diff by the kit.
- `python -I bench/chunks.py --status probecheck`: pc done.
