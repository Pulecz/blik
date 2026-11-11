# 0302 - The suites on testpc while this PC is busy, and a time budget per suite

- **Date:** 2026-11-11
- **Commits:** 24e96a4 (a capital typed as shift + its letter; one video rig per 8 CPU threads);
  ab555bb (the fleet wrapper, the budgets); (this) the runs filed
- **Tier:** 2
- **Decisions:** D-294 (the suites on testpc), D-290 (an enforced budget)
- **Done when:** T-239: what testpc lacks is listed; at a rig-preflight FAIL here, `just
  installed-test` ships the package binary through `fleet.py run testpc --ship ...`, the suites run
  there and their logs come back; 0.6.85's binary gives the same PASS list there as here, its wall
  time recorded. T-238: `just installed-test` prints each suite's seconds against its budget and
  FAILs a suite past it (video 150 s, the others their T-237 time + 25 %), per box.
- **Status:** T-238 met; T-239 met but for one speed bar that testpc misses on its own hardware,
  waiting on the owner's H-127.

> Plain English for an owner who does not read Rust fluently.

## What + why
This PC (desktop) encodes videos for the next 12 hours, and its load check refuses the headless
suites while it does. The owner: "all other busy test must run on the fleet testpc and the
like". `just installed-test` now does that by itself. When the load check FAILs here, it hands the
same suites to `scripts/fleet-installed-test.sh`, which sends them to testpc through exarch's
fleet (bench_kit's `fleet.py run`). It ships:
- HEAD's `scripts/` and `bench/mpv_ipc.py`;
- the blik binary;
- the generated S22 clips;
- the CC0 sets public-camera, public-strips and public-videos-1, about 2 GB.

Only the suites' output comes back. testpc already had everything the suites use: sway, grim,
mpv, ffmpeg, PipeWire, the libraries blik links and Python 3.14. A read-only fleet command checked
it, so no handoff was needed.

Each suite also has a time budget per box, in `scripts/suite-budgets.txt`. The video suite's is
D-290's 150 s on desktop; every other suite's is its time in journal 0301 + 25 %. testpc's rows are
its own runs + 25 %, because a box's numbers never pool with another's. A suite past its budget
FAILs. A suite with no row for the box refuses before the first run, so a new box or a new suite
cannot slip through unbudgeted. After each suite the script prints its seconds, its budget and
the running total.

## Concepts explained
- **Committed files only.** The fleet sends `git archive HEAD`, so a script edited but not
  committed would run in its old form there. The wrapper refuses when `scripts/` differs from
  HEAD.
- **Rigs per box.** The video suite's parallel runner now starts one rig per 8 CPU threads: 4 on
  desktop (32), 2 on testpc (16). Four rigs on testpc missed two speed bars from the shared load
  alone. With two, only the grid bar is left, and that one misses alone too (H-127).
- **The capital letter.** The dialog suite types its scratch path into the file picker. On testpc
  that path lies in a `mktemp` folder with capitals in its name, and the virtual keyboard has no
  key named `U`. A capital is now shift + its letter.

## Key files walked
- `scripts/fleet-installed-test.sh` - the payload, the run, the log in
  `bench/scratch/installed-test-testpc.log`.
- `scripts/installed-test.sh` - `budget`, the fleet hand-over at the load check (`FLEET`,
  `FORCE_FLEET`), the per-suite budget lines.
- `scripts/suite-budgets.txt` - box, suite, seconds.
- `scripts/video-test.py` - `default_rigs`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** testpc's PASS list stands for desktop's (D-294). **Would break if:** a check
  depends on this PC's GPU or display. One speed bar already does (H-127).
- **Assumed:** the box runs every part of a picked suite, since it has no git to pick parts by
  area. **Would break if:** a part needs a file outside the shipped sets; it then FAILs loudly
  there.
- **Risk:** each run ships about 2 GB over the LAN. Measured below as part of the wall time.

## Results (2026-11-11, /usr/bin/blik 0.6.85 shipped to testpc)
- The watched failure, `FORCE_FLEET=1 BUDGET=1 SUITES=compare`: compare 60/60 PASS in 13 s, then
  `CHECK FAIL: compare-test took 13 s, past its budget of 1 s on testpc (T-238)`, exit 1; 37 s by
  the clock, the shipping included.
- The full pass through `just installed-test` with `FORCE_FLEET=1` (04:44-04:52), every suite
  inside its testpc budget:

| suite | checks | seconds | budget |
|---|---|---|---|
| chrome | 33/33 | 15 | 19 |
| dialog | 31/31 | 29 | 38 |
| video (2 rigs) | 338/340 | 226 | 282 |
| plugin | 147/147 | 81 | 100 |
| ipc | 266/266 | 35 | 45 |
| compare | 60/60 | 12 | 17 |
| collage | 59/59 | 34 | 42 |
| **all** | | **432** | **543** |

  457 s by the clock with the 2 GB payload. The two video FAILs are one check, "a video's grid
  frame takes at most 150 ms (median)" (D-186), counted again under its rig: 317 ms there. Alone
  on testpc it takes 182 ms in three runs in a row (desktop: 108 ms), so the miss is testpc's CPU,
  not the shared load. Every other check gives the same answer as on desktop. Which bar testpc
  holds is the owner's call (H-127).
- On the way, two FAILs that were the suites' own: dialog's typed path with a capital, and four
  video rigs on 16 threads (two speed bars beside the other rigs). Both fixed in 24e96a4 (see
  Concepts).

## How to verify
```
FORCE_FLEET=1 BUDGET=1 SUITES=compare sh scripts/installed-test.sh /usr/bin/blik
FORCE_FLEET=1 SUITES="chrome dialog video plugin ipc compare collage" sh scripts/installed-test.sh /usr/bin/blik
```
