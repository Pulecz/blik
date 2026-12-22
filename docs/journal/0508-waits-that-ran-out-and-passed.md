# 0508 - waits that ran out and passed

- **Date:** 2026-12-22
- **Commits:** this commit, and the one that closes T-503
- **Tier:** 2
- **Decisions:** D-290 (the video suite's budget)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The video suite took 318 s on testpc, over its budget of 309. Its three longest parts were timed line by line, and two of
them paid for nothing.

A check waits for a line or a value, at most so many seconds. When the wait runs out, the suite goes on, and the next
check decides. If that one looks at something else, it passes, and nobody learns that the wait never saw what it waited
for.

- `keys` asked for the video's place as `(place or -1) >= 0`. In Python 0.0 counts as "nothing", so a video paused at its
  start read as -1, and three waits of 8 s ran to their end in every run.
- `collagevideo` waited 15 s for `first-paint` in a folder of clips. blik prints that line for a picture only.

**A wait of a second or more that runs out now says so**, with its file and line, in every suite. A PASS no longer hides it.

`keys` also tests mpv's own controls (its right-click menu, its wheel). blik's strip is a single video's default since
T-504 and takes those, so the part names `single_ui = "uosc"`.

**The first whole run on testpc with those notes** (305 s, 590 of 591) named eleven waits. Three check that something does
NOT happen, so they have to run out: they are `never(...)` now, with the reason beside it, and print nothing. Three more hid
the same kind of fault: the `0.0` again, a log line that was looked for whole but goes on after the words, and two frames
awaited from a window that had nothing left to draw. The other four were the failing check itself.

**That check was right to fail.** In the tiles, a video in a view tile had its pause and next in the row at the tile's top.
With blik's strip as the default it has the strip of a single video at its bottom instead (DESIGN 44.4), so `rowclick` looks
for the buttons there.

`tools` encoded an 18 s clip three times, the third only to look at the bar on the status plate. The bar is read during the
first of them now: 32 to 25 s here. The parts' seconds that divide them over two rigs were the old ones, and the runner
prints when each rig ended, so a lopsided split shows.

**The result:** the whole suite took 272 s on testpc (318 before, the goal was 285), every check green, and no wait ran out.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a wait that runs out is a fault of the suite. **Would break if:** a check waits to see that something does
  NOT happen; that is what `never` with its reason is for.

## How to verify
`PARTS=keys,collagevideo python -I scripts/video-test.py`: no FAIL, no `NOTE  a wait ran out`.
