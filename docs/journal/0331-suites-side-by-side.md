# 0331 - the six non-video suites side by side (T-276)

- **Date:** 2026-11-13
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-314 (the six suites after the video suite, on its lane count, longest first;
  the timing checks alone after)
- **Done when:** `just installed-test` runs chrome, dialog, plugin, ipc, compare and collage on
  `nproc / 8` lanes after the video suite, the longest budget first; each suite's lines whole and
  in order, with its seconds and the running total; the timing checks alone after
  (`SUITE_TIMED`); the same check counts as one after another; the phase's wall time printed and
  budgeted; one green run on desktop.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
After the video suite, `just installed-test` ran the other six suites one after another: 183 of
0.6.96's 323 s (journal 0327). Each suite already runs on its own private headless desktop with its
own scratch folder, and the two that serve pictures over HTTP (ipc, dialog) ask the system for a free
port, so nothing stops them running at once. Now they do:
- **`scripts/suite-lanes.py` (NEW)** puts the six suites on lanes, one lane per 8 CPU threads as the
  video suite's rigs (4 on desktop, 2 on testpc; `LANES=N` sets it). The longest budget goes first,
  onto the lane with the fewest seconds so far; a lane runs its suites one after another. Each suite
  writes to its own `bench/scratch/installed-test-SUITE.out`; when a suite's process exits, its
  PASS / FAIL / NOTE / launches lines are printed together, never mixed with another suite's, with its
  CHECK line, its seconds and the phase's seconds so far. Every wait is a process's exit.
- **Timing checks alone after.** A check that measures time would measure the other suites' load if
  it ran beside them. Each suite with one has a switch, `SUITE_TIMED`: `skip` beside the others,
  `only` alone afterwards, `all` (the default) for a suite run by hand; any other value refuses the
  run. plugin-test's alone part is the sharpness launches (X's work per frame during the pass and
  frames kept coming; its launch goes on to Y's marks, and Z's `assess = false` launch rides along, 1 s);
  collage-test's is the CPU share of a slideshow with the progress bar (and the 4 s without it that
  it compares against). chrome-test's 10 starts are already skipped in the package test
  (`BLIK_OLD=none`), so chrome has no alone part.
- **Budgets.** Each suite keeps its budget (its seconds beside the others plus alone), and the
  phase's wall time has its own row, `lanes` in `scripts/suite-budgets.txt`. Until T-241's three
  runs measure it, `lanes` is the sum of the six suites' rows (desktop 229 s, testpc 261 s): it
  catches only a phase slower than the old one-after-another run.

The run, on the installed 0.6.96, desktop, the six suites alone (`SUITES` without video; the full
runs with the video suite first are T-241's three):
- lanes: plugin | dialog, compare | collage | ipc, chrome;
- the phase 55 s (one after another on 0.6.96: 152 s for the same six);
- check counts the same as one after another: plugin 92 + 23 alone = 115, collage 58 + 1 alone =
  59, ipc 266, compare 60, chrome 33, dialog 31 (564), every one PASS;
- beside the others each suite took about what it took alone: ipc 31 s (30 before), dialog 31
  (32), plugin 31 + 4 (34), collage 23 + 6 (32), chrome 15 (14), compare 10 (10). The longest lane,
  ipc then chrome, is 45 s; the alone part 10 s.

## Concepts explained
- **Print when done, not as it comes.** Six suites writing to one terminal at once would mix their
  lines. Each writes to its own file; the runner prints a suite's lines once its process has exited,
  under a lock, so each block reads as the suite's own run did.
- **Longest first.** Putting the longest jobs first onto the emptiest lane keeps the lanes even
  without knowing the exact times; the budgets stand in for the times.

## Key files walked
- `scripts/suite-lanes.py` (NEW) - the lanes, the blocks, the alone part, the budgets.
- `scripts/installed-test.sh` - the video suite in its loop as before, the rest through the lanes;
  the budgets' sum is the video row plus the `lanes` row.
- `scripts/plugin-test.py`, `scripts/collage-test.py` - `SUITE_TIMED` (`timed_only`, `bar_cpu`,
  `two_pictures` in collage-test).
- `scripts/suite-budgets.txt` - the `lanes` rows.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the suites share no file, port or desktop. **Would break if:** a suite starts
  writing a fixed path outside its own scratch folder or binds a fixed port; the two running at once
  would then fail at random. Today: each rig and scratch folder is named per suite, the HTTP servers
  bind port 0.
- **Assumed:** a suite's checks other than the alone ones hold under the others' load (they wait on
  events, T-236). **Would break if:** a check hides a time bar in a wait's timeout; it would FAIL
  only beside the others, and its line would say which.
- **Assumed:** each suite's rig starts beside the other suites. A rig's load check (bench_kit's
  `Rig.up`) counts only its own suite's processes as ours, so the other suites' work counts as
  foreign load against its 1.5-core bar. That is right for load: they are load, and the timing
  checks run alone after. **Would break if:** the box sits near the bar with the owner's own work;
  a lane's later suite then refuses ("rig: refusing to start, the box is busy", the load named),
  loud, never a false PASS. On a free box the first wave and the later suites started in every run
  of 2026-11-13 (journal 0332); the refusals that day came with the owner's browsers at 2 to 5
  cores, which refused the video suite alone too.

## How to verify
- `FLEET=0 SUITES="chrome dialog plugin ipc compare collage" just installed-test`: the lanes line,
  six blocks and two alone blocks, `lanes: N s of 229 s on desktop, 564 checks in 6 suites`.
- `SUITE_TIMED=bogus python -I scripts/plugin-test.py`: refuses (exit 2).
