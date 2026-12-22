# 0501 - blik's strip is a video's default, and its height a setting

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-419, D-429 (built)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**The default (T-504).** A config that does not name `[video] single_ui` now gives a video blik's strip. Under it the
video core loads no mpv script, so somebody who has uosc in blik's mpv folder would see their controls vanish after an
update. blik counts what it leaves out (the `.lua`, `.js` and `.so` files of `scripts/`, a folder with a `main` file, and
what a profile adds) and says it at a start's first video, with the line that brings them back. Naming the setting, either
value, ends the message: the config parser remembers whether the key was there, not only its value.

A window another program started (`--input-ipc-server`) says nothing on screen: that program picked the scripts, and it
starts one blik per tile, so its user would read the line again and again. The number is in `--verbose`'s output.

**The height (T-505).** `[view] strip_height`, 24 to 64, for pictures and videos in the window. Everything else is worked
out from it in `style.rs`: `strip_icon` (9/16 of it) and `strip_text` (13 points up to 32, then a point for every 4). The
lists over the strip take 7/8 of it per line. So there is one number to change and no second setting for the text. The strip's
height also decides the lowest window that still shows it, since at 64 it would cover a small one.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody needs mpv scripts and blik's strip together. **Would break if:** a user has a script that draws
  nothing (a sponsor skipper, a history): it does not run either, and `"uosc"` is the only way to have it.
- **Assumed:** the folder's scripts are counted as mpv 0.42 loads them. **Would break if:** mpv adds a file type; then the
  message is missing for that one.

## How to verify
`LOOK=strip python -I scripts/look-test.py`: the strip at 32, 24 and 64, 12 checks.
`PARTS=single python -I scripts/video-test.py`: the message with an unnamed setting, none with a named one. The parts that
test mpv's own controls (`uosc`, `mute`, `progressbar`, `thumbnames`, `profile`, `codecswitch`) name `"uosc"` now.
