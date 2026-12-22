# 0497 - one video in two designs, side by side (h188 and its replay)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new (D-386: a look is compared side by side; D-415 waits for the pick this script asks for)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
`[video] single_ui` stays `"uosc"` until the owner says otherwise. `h188-single.sh` opens the same three public videos in
two windows, blik's strip left and uosc with thumbfast right, and asks at its end which one is the default. The replay
drives the script's own configs, window places and steps headless, in the script's order and in another one.

**What the replay found.** The script floats each window and gives it half the screen, in one command to sway. The right
window sometimes kept the whole screen's width: three times in ten runs it reached past the edge. Two windows lie side
by side at first, and floating the left one makes sway stretch the right one over the screen. The right one's
own resize then came while it was still drawing for that stretch, and sway takes a floating window's late picture
as its new size. The first cure here, asking again until sway reports the width, was not enough: the late picture can
come after the report (seen once on the package). Now the left window is placed before the right one starts, so
nothing stretches a window that is being placed. The older script h183 has the same fault; it is done and stays as it is.

## Evidence
On the package 26 of 26 six times in a row, with a check at the end that both windows still have their places. The
video suite's new part `single` takes 13 s; its place in the split of a parallel run is set to that. The strip
and its lists read by eye on the package, with the icons the bench build lacks.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** uosc and thumbfast lie in mpvtender's plugin folder, as h183 did; the script says so and stops when not.
- The first click on uosc's timeline can come before uosc is up; the replay clicks again, as a hand does.

## How to verify
`BLIK=target/release/blik ROUTES=h188 python -I scripts/route-replay.py`.
