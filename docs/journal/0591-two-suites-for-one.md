# 0591 - Two suites for one, and what 0.8.4 was tested with

- **Date:** 2026-12-29
- **Commits:** this one; the package 0.8.4-1 is of 3f13a131
- **Tier:** 2
- **Decisions:** none new; D-258, D-290 and D-314 hold
- **Done when:** T-631: the suites end within their budgets again, no check fewer

## What + why
The package 0.8.4-1 ran all headless suites on testpc: 1,982 checks, none failed, the whole video suite among them, since
the Mac's code and the repairs had touched 25 files of the player. Two lines were red all the same, both about time: the
suite `ipc` took 122 s of its 45 s, and with it all suites side by side 244 s of 180 s.

The cause was mine: steps 6 to 12 added seven parts to that one suite, each for repairs, and I measured each part alone,
never the suite. So it is two suites now, `ipc` and `window`, one script, which run side by side. The dearest check turned
120 pictures of 8 megapixels to see that the window answers meanwhile: eleven seconds. Forty show the same.

And testpc has three lanes now, not two. The nine suites beside the video one: 1,306 checks, 0 failed, 163 s of 180 s; `ipc`
55 s of 67 s, `window` 61 s of 74 s. The video suite had run before: 676 checks, 0 failed.

## Concepts explained (Rust / Wayland / GPU / terminal)
**A lane.** The suites start blik in a desktop of their own that nobody sees. Two or three such desktops fit on testpc at a
time; each is a lane, and the suites are dealt over them, the longest first. A suite that is longer than all others together
sets the time of the whole run, however many lanes there are.

**`os.execv`.** `window-test.py` sets one variable and then becomes `ipc-test.py`: the same process goes on with another
program. So whoever started it still knows its number and can stop it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the parts of the two suites share nothing. **Would break if:** two wrote into one folder: each suite has its
  own now, and its own desktop.

## How to verify
`SUITES="ipc window" just installed-test`, or one part: `IPC=many python -I scripts/window-test.py`.

## Rust KB feedback
None.
