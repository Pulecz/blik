# 0327 - the launch ledger: where each suite's time goes, launch by launch (T-241 preparation)

- **Date:** 2026-11-13
- **Commits:** e434542 the ledger and its hooks; 64806be its files in one folder; (this) checks
  per part, `scripts/launch-inventory.py`
- **Tier:** 2
- **Decisions:** none new (D-290 the suites' budgets, D-300 desktop's video budget until T-241)
- **Done when:** (T-241's first part, this session's plan step 7) every suite records each launch's
  part, seconds from start to exit and the checks that ran while it was up, prints `launches PART:
  N, S s, C checks` per part and writes `SUITE-PID.json` into bench/scratch/launches/; `just
  installed-test` collects it, and the inventory (per suite and part, the slowest launches
  first) goes into this entry and T-241's row.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
T-241 asks for fewer blik launches per suite: checks that could share one running blik, and checks
that test the same thing twice. Before any merge can be proposed, the suites have to say where their
time goes. Their totals are known (T-238 prints each suite's seconds against its budget), but not
how many times each suite starts blik, how long each start stays up, or how many checks one start
carries. A launch that runs for 3 s to back a single check is the kind of thing a merge saves; a
launch that carries 40 checks is not.

`scripts/launch_ledger.py` is a small shared module the suites import:
- `part(name)`: the part the next launches belong to (the video suite has parts; the others are
  one part each, named after the suite).
- `started(pid, name)`: called right after each launch (`blik`, or the video suite's `mpv` and
  helpers). It opens a pidfd on the process and a thread waits on it, so the exit time is the real
  one, not a poll's step (journal 0325 met the 31 / 63 ms steps of `Popen.wait`'s polling).
- `check()`: called from each suite's check function; a check counts toward every launch up at
  that moment.
- `part_line` / `report` / `write`: the `launches PART: N, S s, C checks` lines and
  `SUITE-PID.json` in bench/scratch/launches/ (the rig slot and parts of a parallel run's child,
  each launch's part, name, seconds, checks, and whether it was still up at the report).

**The first run lost half of it.** 0.6.96's installed-test kept no `launches` line and only part
of the files: installed-test passes only a suite's PASS / FAIL / NOTE lines to its own output and
deletes each suite's full output after a green run; chrome- and dialog-test's scratch folders (with
their files) are removed at its end; and the video suite's solo parts run as rig 1 again, so their
file overwrote rig 1's. Now every suite and rig writes `SUITE-PID.json` into one folder no cleanup
touches, installed-test empties that folder as it starts and passes the `launches` lines through.

Hooks, one or two lines each: the launch classes of compare-, ipc-, plugin- and video-test, ipc-test's
one raw launch, and the parts / report calls of all seven suites (chrome-, dialog- and collage-test
reach the module through compare-test's helpers, which they already import).

## Concepts explained
- **A pidfd.** Linux hands out a file descriptor for a process; it turns readable the moment the
  process ends. Waiting on it with `select` wakes exactly at the exit, and it does not reap the
  child, so the suite's own `Popen.wait` still collects the exit code as before.
- **Seconds added up, overlaps counted each.** A part that runs two bliks side by side for 5 s
  shows 10 s: the ledger measures what the launches cost, not the wall clock (the suite's own
  time lines keep that).

## Key files walked
- `scripts/launch_ledger.py` - the module and its selftest (`python -I scripts/launch_ledger.py`).
- `scripts/*-test.py` - the hooks.

**Checks per part.** The first full run showed parts that check after their launches exit as
check-less (`firstframe` 20 launches, 0 checks while up). The ledger now also counts each part's
checks, made while the part ran: `launches PART: N, S s, C checks, U while up`. On the package,
`PARTS=firstframe,signal,containers`: 4 + 3 + 14 = 21 checks, the suite's 21/21; 0 + 0 + 1 while up.
`scripts/launch-inventory.py` reads every ledger file of a run as one inventory.

## The inventory (0.6.96's package, all suites, every video part, desktop)
`FLEET=0 VIDEO=all SUITES="chrome dialog video plugin ipc compare collage" just installed-test`: all
green, 323 s of 389 s, the same as the release's run (324 s): the ledger costs nothing measurable.
268 launches, 734 s of launches added up. This run predates the per-part check count, so the
checks per suite below are the suites' own PASS counts, and "while up" is the launch-time count.
- video: 197 launches, 552 s (four rigs and the solo parts; 140 s on the clock), 409 checks. By
  seconds: arustiles 16 launches 105 s, tilechurn 6 / 63 s, tilehttp 6 / 43 s, viewtile 8 / 38 s,
  tools 3 / 36 s, keys 1 / 34 s, collagevideo 7 / 34 s, tiles 8 / 21 s, info 9 / 19 s (3 of them
  mpv), tilesock 21 / 16 s, containers 16 / 14 s; the other 32 parts 0.1-13 s each.
- plugin 32 launches, 61 s, 147 checks (1.9 s a launch); ipc 17, 40 s, 266 (2.3 s); dialog 4, 30 s,
  31 (7.5 s); collage 4, 30 s, 59 (7.4 s); chrome 12, 13 s, 33 (1.1 s); compare 2, 8.5 s, 60.
- Launches up 2 s or more with at most one check while up: 21, 120 s, all in the video suite but
  one (collage 4.1 s): collagevideo 15.5 / 5.5 / 3.1 s, arustiles seven of 4.0-9.6 s, viewtile four
  of about 5.2 s, tilehttp two of 5.1 s, slideshow_video 7.0 s, end 3.3 / 2.1 s, gridshow 2.2 s.
  Some of them may check after the exit; the next run's per-part count tells.

## A draft for T-241 (the owner's rulings at the next plan's start, D-270)
- **What a merge saves.** The video suite's clock time is its slowest rig's parts plus the solo
  parts (tiles, clipsync, clipzoom, collageload, grid). On desktop's four rigs a launch saved
  elsewhere saves CPU, not seconds; on testpc (fewer rigs) it saves both. So the video merges are
  ranked by the slowest rig's bucket and the solo parts. UNVERIFIED: which bucket was slowest
  (the parent's `rig k, N s since the start` lines; installed-test deletes a green suite's output,
  so the next session runs the suite directly or keeps that output).
- **Candidates, by seconds.** arustiles (16 launches, 105 s; a media library organizer's launch variants, T-221: one
  window per variant by design; whether variants that differ by a socket property could share one
  window is UNVERIFIED); tilechurn (6, 63 s); viewtile and tilehttp (six launches of about 5 s with
  one check each: likely one wait each for a play to reach a point, UNVERIFIED); collagevideo (15.5
  s for one check); containers (16 launches for 14 checks: one blik over a list of the 14 files
  instead of one per file); plugin (32 short launches) and chrome (12); ipc (17 launches for 266
  checks) and compare (2 for 60) are dense already: leave them.
- **Overlaps** (the same thing checked twice) need the checks' texts side by side; the ledger
  gives counts only. The next session lists them per area from the suites' PASS lines.
- **Split proposal** (rows of at most L, ids at the next plan's start): (1) M - the video suite's
  slowest bucket and solo parts merged, desktop's video budget back to 150 s (D-300); (2) S - the
  video suite's lean launches off the critical path (viewtile, tilehttp, collagevideo,
  containers), for testpc's CPU; (3) S - plugin- and chrome-test's short launches merged by area;
  (4) S - the overlaps listed and removed, every suite. Each done when: the suite's checks keep
  their count or each dropped one is named with the check that covers it, and the suite's seconds
  and launches before / after from this ledger.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a check's moment tells which launch it tested (every launch up at that moment
  gets it). **Would break if:** a part runs several bliks at once and checks only one of them:
  the count goes to each, so a merge proposal reads the parts with overlapping launches by their
  code, not by the count alone.
- **Assumed:** the hooks cost nothing measurable (a thread per launch, a lock per check). **Would
  break if:** a suite's total moves by more than 5 % on the release's run.

## How to verify
- `python -I scripts/launch_ledger.py`: `launch_ledger selftest: PASS`.
- `just installed-test`: a `launches ...` line for each part of the video suite and one per
  other suite, and one `SUITE-PID.json` per suite (the video suite: one per rig and one for its
  solo parts) in bench/scratch/launches/.

## GUI KB feedback
- T-267's close went into the KB as a Battlefield of "The render thread calls only the render API"
  (gui_lessons_learned 43a13e0). Its `make citations` FAILs on two citations older than that
  commit: `lessons/egui.md:28` and `research/02-unda-gui.md:48` cite unda's
  `vendor/eframe/UNDA-PATCH.md`, which no longer exists.
