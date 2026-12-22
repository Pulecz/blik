# 0498 - two checks that held only on the bench build; the suite's split measured anew

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new (D-258: one run on the package, a stale check corrected and its part run again)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.147's run on testpc gave 583 of 586 in the video suite, and it took 318 s of its 309 s. All three fails were the
checks', not blik's:

- **The row too wide for its tile** (two checks in `tilebuttons`). Since T-477 the strip holds previous, pause and next,
  so the row has only info, big, maximize and close beside the twelve buttons the check adds. The build the parts are
  written on has no icon font and draws words, which are wide; the package draws icons, and all sixteen fit. The check
  now makes the tile narrow enough for both.
- **Fullscreen in `single`.** The check compared the window's size before and after. On testpc a window alone has no
  title bar, so both are 3440 x 1440. It asks sway for its fullscreen state now.

**Why neither showed before the release:** the parts ran on the bench build and on this PC only. That the bench build
has no icons cost a run before (T-406, T-478); T-502 gives it the icons.

**The time.** The table that splits the parts over two rigs still had desktop's seconds of 0.6.96. With testpc's of today
the rigs are even (246 and 246 s instead of 250 and 242), which saves 4 s, and the fails themselves waited about 8 s. So
the next run should take about 306 s: inside, with nothing to spare. T-503 looks for the cost.

## Evidence
On the package here: `tilebuttons` 16 of 16, `single` 23 of 23; on the bench build `tilebuttons` 16 of 16. testpc's run
of both on the package follows this commit, and the tag follows that.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a button is about 37 px wide as an icon. **Would break if:** the row gets smaller buttons: the check
  prints the tile's size when it fails.

## How to verify
`PARTS=single,tilebuttons python -I scripts/video-test.py` with `BLIK=` the package's.

