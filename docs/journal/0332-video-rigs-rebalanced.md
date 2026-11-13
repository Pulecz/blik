# 0332 - the video suite's rigs rebalanced, tiles split, the budgets measured (T-241)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-314 (budgets after three green runs: each suite's longest + 25 %, the video
  suite 150 s on desktop; D-300 ends)
- **Done when:** the video suite's slowest rig and solo parts read from its `rig k, N s since the
  start` lines, a merge there if one is left; three green `just installed-test` runs in a row on
  desktop inside the new budgets; testpc's fleet run green and its budgets set the same way.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The video suite runs its parts on four headless rigs at once, then five parts alone on rig 1
(their timing bars would measure the other rigs' load). Its run on the installed 0.6.96, read from
each part's `rig k, N s since the start` line:
- the four rigs ended at 88, 93, 80 and 99 s: the split had used each part's seconds from 0.6.85
  (`PART_SECONDS`), and since then `tools` grew from 32 to 38 s, `containers` fell from 18 to 14
  (journal 0330), and `firstframe` and `clipback` had no row at all (each counted as 10 s);
- the alone phase took 42 s (99 -> 141): `tiles` 21, `clipsync` 10, `collageload` 5, `clipzoom`
  4, `grid` 1;
- 142 s in all, 8 s under the 150 s the owner ruled: too thin for three runs in a row.

Two changes, no check dropped:
- **`PART_SECONDS` from this run.** With every part's measured seconds the four rigs' shares come
  out at 84-85 s each (with the old numbers 74-93).
- **`tiles` split.** Of its eight launches only the first has timing bars (no tile drops a frame
  over 10 s; a closed tile's vo goes within 150 ms and its free within 50 ms). That launch stays
  `tiles`, alone; the other seven (`tile_sound = "all"` with `tile_focus = "click"`,
  `--tile-sound`, the layouts and alt+l's name, the config's layout, shift+w, wgpu's refusal) are
  the new part `tilesettings`, beside the others. Checks: 23 + 13 = the 36 of before.

The run after: 133 s (rigs ended at 93-97 s, the alone phase 34 s); 408 of 409 checks.

## The FAIL: a collage cell dark for over 1 s (T-277)
The one FAIL was collagevideo's `-, space, Backspace, + and v while playing: every playing cell
at least 90 % lit within 1 s`: after Backspace one playing cell was fully dark (0.0) a second
after the key. The same check FAILed 1 of 6 runs in journal 0309 and was not reproduced in 0313;
T-250 closed with the grid's fix and left it unexplained.

Measured since: collagevideo beside the heaviest parts (tools, arustiles, keys on four rigs), six
runs, all PASS; the key to every cell lit took 0.12-0.29 s (Backspace 0.12-0.13 s). So the bar is
not tight: the FAIL is one cell dark eight times longer than usual. A lead from the code, UNVERIFIED:
a cell shows its core's texture from the moment mpv reports a position (`collage_video_cell`,
crates/blik/src/collage_video.rs), and mpv sets the position before it queues the first frame
(D-312), so a new core whose first frame is late shows black instead of its still. The other kind
is T-258's: an older core's texture black after a reshape. The check now tells them apart on a
miss: it names each dark cell, whether its core started after the key, and when every cell was
lit (looking 5 s more); every run prints each key's seconds to all lit. T-277 (S) waits on the
next FAIL's numbers.

## Concepts explained
- **Weights for a split are measurements, not constants.** The longest-first split is only as
  even as the seconds it is given; a part that grew or shrank since they were measured unbalances
  every run until they are measured again.
- **Alone means only the timing.** A part runs alone for its timing bar; the rest of its checks
  have no reason to wait for the others.

## Key files walked
- `scripts/video-test.py` - `PART_SECONDS`, `tile_clips`, `tiles_part`, `tilesettings_part` (NEW),
  `PART_AREAS`, `PART_ORDER`, `collagevideo_part`'s lit check.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the parts' seconds stay near this run's. **Would break if:** a part grows a lot; the
  rigs unbalance again, which the `rig k` lines show.
- **Assumed:** tilesettings' launches hold beside the other rigs (they wait on events, no time
  bar). **Would break if:** one hides a bar in a wait; it would FAIL only in the parallel phase.

## How to verify
- `BLIK=/usr/bin/blik BLIK_OLD=none python -I scripts/video-test.py`: `rigs: 4, then 5 part(s)
  alone`, 409 checks, the `rig k` lines.
