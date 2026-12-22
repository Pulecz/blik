# 0313 - the video suite on desktop: three runs inside 160 s, the grid frame's FAIL placed, the fleet's fetch

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-300 (desktop's video budget 160 s until T-241), D-294 (the fleet box), D-295 (speed
  bars per box), D-186 (the grid frame's 150 ms)
- **Done when:** T-249: three runs in a row inside desktop's 160 s. T-243: the collage's six-cell
  load phase runs while no other rig plays, and three 4-rig runs in a row PASS. T-248: the fetch's
  cause named; a forced FAIL brings its `.out` and a `.ppm` back and the wrapper prints the FAIL's
  numbers. T-250: the cause named (the owner's browsers or the other rigs) and fixed, then three
  4-rig runs PASS both checks.
- **Status:** T-249, T-243 and T-248 done. T-250's cause is named; its fix waits on the owner's
  ruling (the plan's R3).

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The video suite runs its parts on four headless rigs at once, then the parts that need the box
to themselves (SOLO_PARTS) one after another on rig 1. On desktop it sat at its budget: journal
0310's runs took 146-176 s against 160, and two timing checks FAILed once each beside the owner's
browsers. This entry is the three runs on the 0.6.89 package, the two timing checks taken apart,
and the fleet wrapper's missing output from testpc.

## Concepts explained
- **Beside the browsers, or beside the other rigs.** A check that FAILs only under load can blame
  two neighbours: the owner's own programs (rig-preflight counts their busy cores) or the suite's
  other rigs, which play videos at the same time. Running the part on one rig, with the browsers as
  busy as before, tells the two apart: if it still FAILs, the browsers did it; if not, the rigs.
- **A median over two groups.** The grid check takes the middle of eight thumbnail times. The
  eight fall into two groups, four near 55-90 ms and four near 105-190 ms, and the median (the
  fifth of eight) is the slow group's fastest. Anything that slows the slow group moves the median
  by its whole amount; the fast group cannot pull it back.
- **Why nothing came back from testpc.** installed-test deletes its per-suite `.out` files when
  every suite passes (they would only repeat PASS lines). So a passing fleet run had nothing to
  fetch, and the empty fetch looked like a broken pattern. fleet.py's pattern was right all along:
  its `*` matches across folders.

## Key files walked
- `scripts/fleet-installed-test.sh` - the grabs at a FAIL listed at any depth, since a parallel
  run's rig keeps its own scratch one level deeper (`video/rK/PART/*.ppm`).
- `scripts/video-test.py` - `grid_part` (the median and the bar), `SOLO_PARTS`.
- `scripts/speed-bars.txt` - desktop's `grid_frame` 150 ms.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the grid's median FAILs from the other rigs' video decode, not from the browsers.
  **Would break if:** a one-rig run FAILs while the browsers are busy; 10 of 10 PASSed at
  contenders' load 0.19-1.24 cores. **DESIGN bet:** D-295.
- **Assumed:** the lit check's single FAIL (journal 0309, 1 of 6) is rare, not gone. **Would break
  if:** it FAILs again; it PASSed 13 of 13 here, with no cause named.
- **Assumed:** the slow four thumbnails are the four 2160p clips. UNVERIFIED: the thumbnail line
  names no clip.

## Results (2026-11-13, desktop, the 0.6.89 package, the owner's browsers busy)
- T-249 and T-243: three `RIGS=4 VIDEO=all` runs in a row, video 391/391 each, 150, 151 and 150 s
  against 160. The first run also ran chrome 33/33, dialog 31/31, plugin 147/147 and ipc 266/266:
  290 s of the 336 s total budget. The collage's load phase alone (`collageload` in SOLO_PARTS)
  PASSed its frame-gap check in all three.
- T-250, the grid frame (bar 150 ms):
  - with `collagevideo` on a second rig (six cells playing): medians 121, 144, 151, 138, 127, 133,
    128, 135, 154, 149 ms, 2 of 10 FAIL (151 and 154);
  - alone on one rig (`AS_GIVEN=1 PARTS=grid`): 120, 109, 122, 117, 113, 108, 115, 107, 106, 108
    ms, 10 of 10 PASS;
  - in the three 4-rig runs above: PASS three times.
  - Cause: the other rigs' videos, not the browsers. Alone the median sits 20 % under the bar;
    another rig's decode lifts the slow group by 20-40 ms, which is the whole margin.
- T-250, the lit check ("-, space, Backspace, + and v ... at least 90 % lit within 1 s"): 10 of
  10 PASS beside the grid, 3 of 3 in the 4-rig runs. Not reproduced.
- T-248, testpc with the grid's bar forced to 1 ms (`BARS=grid_frame=1`): `installed-test-video.out`
  came back and the wrapper printed the FAIL's numbers (median 213 ms, bar 1 ms). No part's grab
  FAILs on demand, so the `.ppm` path was checked offline: fleet.py's anchored pattern
  (`^\./image_viewer_organizator/bench/scratch/video/.*\.ppm$`) and the wrapper's new listing both
  match `video/r1/clipzoom/drag-before.ppm`.
- Open tasks after this entry: 18 (17 open or waiting, T-144 parked).

## H-131, the 0.6.89 package (the owner, 2026-11-13)
- `/usr/bin/blik` is the built binary (sha256 4799d41aceeba62b...). No empty tiles window beside
  the play (T-251 holds on the owner's desktop).
- A video played from the media library organizer was broken 3 times of 4, the same video fine in
  blik alone: T-221 is not fixed. h131's window count read 0 during the play and printed ok
  (POSTMORTEM 2026-11-13). The owner ran h131 again: 1 tiles window during the play, a broken
  tile again, no empty window. H-132 repeats the play four times with each play's tile logs
  digested beside its answer.
- `scripts/tile-log-digest.py` reads 0.6.89's `again` lines and GL-state tails (selftest 18/18),
  so H-132's digests carry T-253's new evidence.

## The owner's ruling for T-250 (R3)
- A. The grid part into SOLO_PARTS: it takes about 1 s, so the suite goes from 150-151 s to about
  152 of 160. Against: the solo phase grows with each part moved there, and the margin left is
  about 8 s until T-241.
- B. The median over the 1080p clips only. Against: the slow four being the 2160p clips is
  UNVERIFIED (the thumbnail line needs the clip's name, a blik change and a release), and D-186's
  bar would then not cover 4K clips.
- C. desktop's bar raised from 150 to 180 ms. Against: a 20 % slowdown of the grid on one rig
  passes unseen, and D-186's 150 ms becomes a NOTE line on desktop.

## How to verify
```
BLIK=/usr/bin/blik AS_GIVEN=1 PARTS=grid python -I scripts/video-test.py
BLIK=/usr/bin/blik PARTS=grid,collagevideo python -I scripts/video-test.py
RIGS=4 VIDEO=all SUITES=video just installed-test
```
The T-250 runs above set `BENCH_KIT_FORCE=1` on purpose: the rig refused the first tries on the
owner's load, and that load was the thing measured.
