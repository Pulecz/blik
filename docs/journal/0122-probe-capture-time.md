# 0122 - T-061 offline: the DP-1 drift is the probe's own capture time

- **Date:** 2026-10-11
- **Commits:** this commit
- **Tier:** 2 (a new read-only bench tool, `bench/probetime.py`)
- **Decisions:** none; T-061's leads re-ranked, a compare proposal for the kit
- **Done when:** (plan, agreed with the go) the journal says what explains the t060 A vs C
  FAIL, the 2026-10-09 -> 10-11 drift and S16's control, and proposes a compare rule; a
  selftest in `just bench-test`.

> Plain English for an owner who does not read Rust fluently.

## What + why
You gave the go for T-061's offline analysis: no display, no bench run, only the result
files already on disk. The plan was to count S16's "two groups one refresh apart" in every
result since 2026-10-09. Reading how the probe times a picture turned up a better
explanation on DP-1, and it was in the result files all along.

**How the probe times a picture.** The probe samples a small square of the screen in a loop.
Each sample is one whole `grim` run: start a process, connect to sway, copy the square,
write it out. A picture counts as shown at the middle of the second sample that sees it (two
in a row, so a flash does not count). So every open and next time includes about one and a
half capture times after the picture really appeared. Each result row already records the
longest capture of the last 50 (`probe_period_max` in its note).

## Result
- **The captures got slower on DP-1 between the days, only while a viewer draws.** The
  median capture max per file was 12-14 ms in every DP-1 file of 2026-10-09 and 17-18 ms in
  every DP-1 file of 2026-10-11. Headless stayed at 11-13 ms on both days. On a still screen
  (the 5 s check before each chunk) DP-1 captures were the same on both days: median 5.6-6.3
  ms, max 6.8-13.5 ms.
- **A run's time rises with its capture time.** blik's next image on DP-1, by the run's
  capture max:

| capture max | 2026-10-09 (rel-A, B, C) | 2026-10-11 (t060 rel-A, B, C) |
|---|---|---|
| 11 ms | 22.9 ms (14 runs) | - |
| 12 ms | 25.8 (14) | - |
| 13 ms | 30.6 (8) | - |
| 14 ms | 34.3 (4) | - |
| 17-18 ms | - | 35.7 (10) |
| 19-20 ms | - | 36.9 (18) |
| 21-23 ms | - | 39.4 (12) |

- **The drift, per viewer** (next image, median ms, capture max in brackets; 2026-10-09 g80
  night, 2026-10-11 parity day 1 on DP-1 and headless):

| viewer | DP-1 10-09 | DP-1 10-11 | headless 10-11 |
|---|---|---|---|
| blik | 28.8 (12) | 35.9 (18) | 22.0 (10) |
| Loupe | 32.6 (16) | 40.1 (22) | 26.1 (10) |
| nomacs | 38.6 (14) | 47.5 (22) | 38.8 (14) |
| pqiv | 28.3 (12) | 31.8 (20) | - |
| qView | 31.2 (12) | 37.5 (18) | 27.0 (13) |
| XnViewMP | 98.3 (15) | 104.2 (22) | 87.8 (12) |
| oculante | 91.1 (14) | 98.7 (17) | 81.4 (10) |
| swayimg | 43.9 (12) | 48.5 (13) | 41.0 (12) |
| feh | 145.5 (12) | 147.6 (14) | 141.8 (10) |
| imv | 75.5 (12) | 73.9 (14) | 66.2 (11) |
| nsxiv | 104.2 (12) | 107.9 (14) | 102.7 (10) |
| Geeqie | 159.0 (13) | 84.8 (12) | 78.0 (10) |

The six viewers whose captures slowed by 6-8 ms (blik, Loupe, nomacs, pqiv, qView, XnViewMP)
moved +3.5 to +8.9 ms; the four whose captures moved 1-2 ms (swayimg, feh, imv, nsxiv) moved
-1.6 to +4.6 ms. A tendency, not a law. Geeqie's drop is its own 3.2 -> 3.3 update (journal
0118).

- **t060's A vs C FAIL** (blik's probe delay 35.7 against 27.1): A had no run with a capture
  under 17 ms; C had six at 13-17 ms, and those gave 23.9-26.0 ms. Two of C's runs had long
  captures (26 and 29 ms) and short delays (26.3 and 23.6 ms): the longest of the last 50
  captures is a rough stand-in for the one that timed the picture.
- **S16's headless control** (next 22.0 against 26.3 ms) is NOT explained this way: both
  runs had capture max 10-12 ms. There the refresh groups of journal 0119 still stand. On
  DP-1, journal 0119's reading of rel-B (8 runs at 22.6-27.4 ms, 7 at 33.4-39.8) is better
  read as runs with short and long captures.

## What it means
- DP-1 screen times carry the probe's own capture time, and that capture time changed
  between days while nothing in blik or the viewers did. Comparing DP-1 numbers across days
  is only fair between runs whose captures took the same time.
- Why the captures slowed on 2026-10-11 is still open. They slow only while a viewer draws,
  and more for some viewers than others, which points at the graphics card being shared
  (sway draws each copy on it too). Leads, UNVERIFIED: another program drawing on the card
  that day; the card's clock state (recorded only since 2026-10-11).
- The fix belongs to the probe, which bench_kit owns once T-055 moves blik's DP-1 path
  there: time a picture by the frame's own timestamp instead of by when a `grim` process
  returns. A probe that stays connected to sway and reads each copied frame's timestamp
  would not depend on how long a capture takes (wlr-screencopy's `ready` event carries a
  timestamp: UNVERIFIED until a spike reads it).

## Proposals
- **For the kit's compare** (handoff): print both sides' median capture max next to every
  screen time, and answer NOT COMPARABLE when it moved by more than 3 ms, instead of a FAIL
  that blames the viewers.
- **For T-061:** a ~10 minute DP-1 check when you can lend the screen (H-50): the same
  3-viewer chunk with the desktop as it is, then with the extra terminals and any player or
  browser closed. If the captures speed up, the trigger is the desktop's load on the card.

## Key files walked
- `bench/bench.py` - `grab` (one `grim` process per sample), `Probe.run` (samples stored as
  middle time and duration), `detect_image` (the second content sample; the max of the last
  50 durations goes into the note).
- `bench/probetime.py` (NEW) - reads `probe_period_max` back out of result CSVs: one line
  per file, or a metric's median per capture max (`--by-capture`). `--selftest` on a
  synthetic CSV; in `just bench-test`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the longest capture of the last 50 stands for the capture that timed the
  picture. **Would break if:** the slow capture came before the change; then the per-run
  relation would blur, and it does not on DP-1 (the table above). **DESIGN bet:** none.
- **Risk:** a probe that reads frame timestamps changes every screen time once more; numbers
  before and after it do not compare (like D-117). The kit decides how it is introduced.
- **Risk:** the headless groups (S16) remain unexplained by this; a frame-timestamp probe
  would show whether they are the refresh or the probe.

## How to verify
```
python -I bench/probetime.py bench/results/2026-10-09-desktop-overnight-rel-?.csv \
    bench/results/2026-10-11-desktop-t060-dp1-rel-?.csv
python -I bench/probetime.py --by-capture blik next_t_image \
    bench/results/2026-10-09-desktop-overnight-rel-?.csv
python -I bench/probetime.py --selftest
```
The first prints capture 12-14 ms for 2026-10-09 and 17-18 ms for 2026-10-11; the second
rises from 22.9 ms at 11 ms to 34.3 ms at 14 ms.
