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

**What the replay found.** The script floats each window and gives it half the screen, in one command to sway. When the
window was still starting, sway moved it and the window kept its first, full size: twice in six runs the right one
reached past the screen. The older script h183 has the same line. h188 now repeats the command until sway
reports the width, and the replay does what the script does.

## Evidence
28 of 28 three times in a row after the change, 6 to 8 s each. The video suite's new part `single` takes 13 s; its place
in the split of a parallel run is set to that.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** uosc and thumbfast lie in mpvtender's plugin folder, as h183 did; the script says so and stops when not.
- The first click on uosc's timeline can come before uosc is up; the replay clicks again, as a hand does.

## How to verify
`BLIK=target/release/blik ROUTES=h188 python -I scripts/route-replay.py`.
