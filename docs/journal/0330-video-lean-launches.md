# 0330 - the video suite's lean launches: containers merged, the rest are what they test (T-275)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-314
- **Done when:** `viewtile`, `tilehttp`, `collagevideo`, `containers` and, where a variant differs
  only by something set after the start, `arustiles` share launches (a media library organizer's real launch stays as
  a media library organizer starts it); their checks kept (or drops named); their launches and seconds before / after;
  `PARTS=viewtile,tilehttp,collagevideo,containers,arustiles just video-test` green on the
  installed blik.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
Journal 0327's ledger named the video parts whose launches carry few checks. Each was read for
what its launches are for.

- **containers: merged, 16 launches -> 2.** The part started one blik per container clip to see it
  play past 1 s (9) and one per tool run (6). Now one viewer does both: each clip is loaded over
  the socket with `loadfile ... replace` (the tool runs write new files into the folder, so no list
  index is relied on), and it counts as playing only once its own `time-pos` was seen under the
  mark and then past it, so a reading of the clip before, which played on, cannot pass. mpv keeps
  `pause` and the A-B loop across files, so the load clears them first (a tool run sets both). 14
  of 14 checks, 15 -> 14 s: its seconds are the plays and the encodes, not the starts.
- **viewtile: kept.** Its tiles are helper processes (a view tile is a blik of its own). The four
  launches of about 5 s with one check are `viewtile_beside`, H-112's regression: the view tiles
  must be made while the window already sits beside another window, half the screen, because the
  bug was a view's first frames rendered at the window's size before its cell was known. Adding
  the neighbour to the main tiles window later would test another thing.
- **tilehttp: kept.** Each helper carries its own token and duration from the start (T-178), the
  view tile and the plain window answer T-252's header over their own sockets; a plain window is
  its own process by definition.
- **collagevideo: kept.** Its later launches each start with another folder or flag
  (`--tile-sound=all`, three clips, a 2 s clip, a slideshow), and their seconds are waits the
  checks measure (still playing after 5 s, a page that turns only after the clip played once).
- **arustiles: kept.** Each launch is one of a media library organizer's real launch variants (T-221), which the
  done-when keeps as a media library organizer starts them.

After, on the installed 0.6.96, the five parts on four rigs: 69 of 69 PASS, 42 s on the clock;
launches tilehttp 6, containers 2, viewtile 8, collagevideo 7, arustiles 16 (39 against 53).

## Concepts explained
- **A launch can be the condition, not the cost.** A test that checks what happens at a start, or
  with a process of its own (a helper, a second window), needs that start; merging it removes the
  thing under test.

## Key files walked
- `scripts/video-test.py` - `containers_part` (`load`, `tools_on`), `tool_checks` (NEW),
  `viewtile_beside`, `tilehttp_part`, `collagevideo_part`, `arustiles_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a clip that plays after other clips in one viewer proves what a fresh viewer per
  clip proved. **Would break if:** a container only fails on a viewer's first file (the start's
  own path); the grid's launch and the first clip still cover a cold start.

## How to verify
- `BLIK=/usr/bin/blik PARTS=viewtile,tilehttp,collagevideo,containers,arustiles python -I
  scripts/video-test.py`: 69 of 69, `launches containers: 2`.
