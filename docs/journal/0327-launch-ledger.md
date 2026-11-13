# 0327 - the launch ledger: where each suite's time goes, launch by launch (T-241 preparation)

- **Date:** 2026-11-13
- **Commits:** (this) the ledger and its hooks in the seven suites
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

## The inventory (0.6.96's installed-test)
Filled after the release's run, plan step 7.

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
