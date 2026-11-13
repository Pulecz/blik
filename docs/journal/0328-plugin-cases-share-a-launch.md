# 0328 - plugin-test's cases share two launches (T-273)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-314 (T-241's split: checks that share a config share one launch)
- **Done when:** plugin-test's 147 and chrome-test's 33 checks kept (or each drop named); their
  launches and seconds before / after from `scripts/launch-inventory.py`; both suites green on the
  installed blik; fresh-start cases stay one launch each.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
plugin-test started a new blik for every case: one picture, one config, `i` twice for the full
info view, read the plugin's line, quit. Nineteen of those cases differ only in the picture: eleven
with every plugin on (A D F H J L M O U V BQ), eight with one plugin switched off (E G I K N P W BR).
Each start cost about two seconds, and each "switched off" case waited 3 s for a line that must not
come.

Now each group is one blik (`info_walk`): the pictures are copied, in the cases' order, into one
folder; blik opens the first, `i` twice, then Right to each next picture. Two details make the walk
as strict as the separate starts:
- **Each picture's lines before the next picture.** blik prints a finished plugin job's line
  whatever picture it was for, so a slow job of the previous picture could print after the switch
  and be read as the new picture's. The walk waits, on each picture, until every plugin kind's line
  has come (histogram, colours, screenshot, tilt, assess, brisque, shake, phone), and only then
  presses Right. A check per walk counts the pictures where they all came (11 of 11, 8 of 8).
- **The switched-off group waits for no absent line.** Its config switches every plugin off but
  the histogram, whose line marks each picture as done; after the walk, a switched-off plugin's line
  anywhere in the launch's output is a FAIL. That is stronger than before (any picture, not only
  its own), and nothing waits 3 s per case. `wasm = false` (C) and the histogram's own switch (B)
  keep their own launches: with every plugin off nothing marks a picture done, and `wasm = false`
  would hide whether one switch works on its own.

The numbers, on the installed 0.6.96, desktop's headless rig:
- before (journal 0327's run): 32 launches, 147 checks, 65 s;
- after: 15 launches, 115 checks, 34 s, 115 of 115 PASS; no launch up 2 s or more with at most one
  check (before: 1).

**The 32 checks dropped** are the 19 merged cases' own `first paint` and `blik has the focus` checks
(38): each walk keeps its own two, plus the count above (6). The cases' content checks are all kept,
word for word.

**chrome-test stays as it is.** Its 12 launches are all start-time cases: the four modes and an
unknown mode are read from the config at the start; the first-run question needs a start with no
config (three starts, then Esc's and the unwritable folder's); the toolbar launch already covers the
session switches (`chrome_full`, `chrome_minimal`). Merging any of them would test another path.

## Concepts explained
- **Wait for the end of the work, not for a time.** "Nothing came" is only true once the work that
  would have produced it is over. The off walk lets the histogram stand for "this picture's plugins
  ran", and checks the absence over the whole run, so no fixed wait stands in for the end.

## Key files walked
- `scripts/plugin-test.py` - `info_walk`, `since`, `PLUGIN_KINDS`, `run`, `brisque_picture`,
  `brisque_line`, `swatch_pixels(since)`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** with every plugin on, each of the eight kinds prints a line for every picture.
  **Would break if:** a plugin skips some pictures (a size limit, a format): the walk waits 5 s on
  that picture and its count check FAILs, which names it.
- **Assumed:** one switch per plugin in one config proves each switch as well as one config per
  switch did. **Would break if:** one switch turned off another plugin too; the old cases did not
  catch that either.

## How to verify
- `BLIK=/usr/bin/blik python -I scripts/plugin-test.py`: 115 of 115, `launches plugin: 15`.
