# 0453 - The tile stress test on the owner's screen, and f1vrooom's 8 tiles at 175 Hz (B-97)

- **Date:** 2026-12-19
- **Commits:** this commit (the bench's `--fps`: 258e570)
- **Tier:** 2 (data only: the two CSVs are over the tier 1 line count)
- **Decisions:** D-389 (T-417, the organizer's stress test); the Rust GUI study's D-072 (f1vrooom's GUI is
  egui, its feeds play in blik's grid)
- **Done when:** B-97 holds the owner's DP-1 rows by B-96's rule, and the verdict at 8 tiles goes back to
  the Rust GUI study.
- **Disk:** two CSVs in bench/results (158 lines); the 50 fps clips in bench/scratch/tile-stress (scratch)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-417 measured how many video tiles one blik window plays smoothly on testpc and laptop (B-96). The owner's
own screen was left for the owner's go. The Rust GUI study then asked for the case it needs: f1vrooom, the
owner's race cockpit, plays about 8 feeds in blik's grid on that screen (DP-1, 3440x1440 at 175 Hz), likely at
50 fps. With the owner's go and hands off the screen, one run covered both questions: 8, 16, 20, 25 and 30 tiles
at 30 fps in H.264 and HEVC, then 8 tiles at 50 fps, on the 0.6.138 package. That binary is the installed
/usr/bin/blik (same sha256).

## What the numbers say
Every count was SMOOTH in both codecs: no tile dropped over 1 % of its frames (the worst, 0.33 %, at 25 H.264
tiles). At 8 tiles no tile dropped a frame at 30 or 50 fps, and the window's processes used 11 to 16 % of one
core. desktop does not reach testpc's knee (H.264 failed at 30 there, HEVC at 20). The ladder stopped at 30
because those were the counts asked, not because a count failed. Where desktop stops is not measured.

The frame p95 needs reading with care. It measures the window's gaps between redraws, and blik redraws only
when a tile has a new frame. With 8 tiles at 30 fps, some refreshes bring no new frame, so the gap is one or two
refreshes (6 to 9 ms against the 5.7 ms frame). At 20 tiles a new frame comes nearly every refresh, and p95 is
5.8 ms. A p95 above 5.7 ms is therefore not a missed frame; the per-tile drop counters are.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** synthetic 1080p clips stand in for F1TV's feeds. **Would break if:** the real feeds are larger
  (4K) or in a codec without VA-API decode here (AV1 on this GPU is UNVERIFIED in this bench).
- **Assumed:** 20 s per count shows the steady state. **Would break if:** a slow leak (memory, file handles)
  shows only over a race's two hours; the 30-tile window held 1.61 GiB after 20 s.

## Estimate
Estimated at about 28 minutes; it took 5 (237 s, 44 s, plus making the 50 fps clips). The estimate assumed B-96's
first ladder (two hours with its 99-tile counts and a slow start past the knee). A ladder that never reaches the
knee starts each count in seconds.

## How to verify
`BLIK=bench/scratch/pkg-0.6.138/usr/bin/blik python -I bench/tile-stress.py --rig display --counts 8 --fps 50
--tag dp1` on the owner's go: two SMOOTH lines with 0.00 %.
