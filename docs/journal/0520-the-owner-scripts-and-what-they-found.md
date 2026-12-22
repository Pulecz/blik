# 0520 - the owner's scripts for 0.6.149, and what writing them found

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-434 (what is a copy; the line keeps the keyboard)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
`h190-grid-tree.sh` shows both grids and both trees side by side, `h191-filter-bursts.sh` filters and culls a burst.
Both routes were replayed headless in the script's order and in another one. Doing what the scripts say, by hand and
in order, found two faults that the parts of `look-test.py` had not:

- **A star clicked, then a word typed: the word went to the grid.** A click on one of the bar's icons took the
  keyboard from the line, so `walk` was four of the grid's keys. The line keeps the keyboard now while it is typed in,
  and the icon's word is whole: what is typed next stands beside it. Enter gives the keys back, as before.
- **A plain copy of 30 pictures without EXIF had a dashed line through the whole grid.** The old rule took a run for a
  copy only from 51 pictures on, or when nothing else was in the folder. A file's time has a fraction of a second, and
  files written less than 0.1 s apart on average were written by a copy or a download, not by a camera. A card's file
  system keeps whole seconds only: there it stays a guess, with a dashed line.

**The drawing time**, 10,000 local pictures, 1920x1080, headless, three turns each in changing order:

| | one size step, ms | the arrow held, ms a frame |
|---|---|---|
| 0.6.147 | 0.45 | 0.88 |
| now, `folder` (default) | 0.85 | 0.67 |
| now, `rows` | 1.05 | 1.18 |
| now, bursts folded | 0.60 | 0.88 |
| now, bursts off | 0.65 | 0.69 |

The plan asked for "no slower than 0.6.147" for `folder`. Scrolling is faster; one size step costs 0.4 ms more, once a
key press: more cells fit on the screen, and the bursts are looked up again. A frame at 60 Hz has 16.7 ms.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no camera without EXIF writes ten files a second. **Would break if:** one does, onto a file system with
  fractions of a second: its burst has no line.
- **Accepted:** a slow copy (large files over a network, more than 0.1 s each) still gets a dashed line.
- **Accepted:** after a click on an icon with the line open, `m` or an arrow goes into the line until Enter is
  pressed.
- **Found on the way, not blik's:** a floating window that sway has just resized jumps back when the program draws one
  more frame in the old size (4 of 8 starts). The script asks again until the window keeps its width for 0.6 s.

## How to verify
`ROUTES=h190` and `ROUTES=h191` with `scripts/route-replay.py`, `LOOK=bar,burst python -I scripts/look-test.py`,
`cargo test -p blik-core --lib -- burst capture`.
