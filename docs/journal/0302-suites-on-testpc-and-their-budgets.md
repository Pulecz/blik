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
  waiting on the owner's H-127, ruled the same day (D-295, section below). desktop's run (below)
  adds two: the uosc checks testpc skips (T-244) and the collage's frame gaps beside four rigs
  (T-243). T-239 met in journal 0309: 0.6.88's package gave the same 384 PASS names on testpc
  as here, uosc shipped (T-244 done); T-243 waits on the suite's budget (T-249) there.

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
it, so no handoff was needed. (Superseded by desktop's run below: testpc has no uosc, so the eight
uosc checks skip there with a plain `skip` line that no count shows; T-244.)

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
  depends on this PC's GPU or display. One speed bar already does (H-127). Measured on
  desktop (section below): it holds but for the uosc checks testpc skips (T-244) and the
  collage's frame gaps beside four rigs (T-243).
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
  holds is the owner's call (H-127; ruled D-295, section "H-127 ruled" below).
- On the way, two FAILs that were the suites' own: dialog's typed path with a capital, and four
  video rigs on 16 threads (two speed bars beside the other rigs). Both fixed in 24e96a4 (see
  Concepts).

## desktop's run (2026-11-11 12:21-12:49, its encodes paused)
The owner paused the encodes and asked for the same tests here. ffmpeg showed `T` before and after
every run, and each suite's load check passed, with the owner's other programs running beside
it. Both binaries ran with `FLEET=0 VIDEO=all` and every suite:

| suite | 0.6.86 checks | 0.6.86 s | 0.6.85 checks | 0.6.85 s | budget |
|---|---|---|---|---|---|
| chrome | 33/33 | 14 | 33/33 | 15 | 19 -> 18 |
| dialog | 31/31 | 32 | 31/31 | 31 | 40 -> 40 |
| video (4 rigs) | 353/354 | 125 | 340/346 | 147 | 150 |
| plugin | 147/147 | 64 | 147/147 | 67 | 81 -> 80 |
| ipc | 266/266 | 30 | 266/266 | 30 | 39 -> 38 |
| compare | 60/60 | 10 | 60/60 | 10 | 13 -> 13 |
| collage | 59/59 | 32 | 59/59 | 32 | 39 -> 40 |
| **all** | | **307** | | **332** | 381 -> 379 |

- **The budgets.** desktop's rows are now 0.6.86's seconds + 25 %. Journal 0301's dev-build numbers
  had stood in for them. The video row stays D-290's 150 s.
- **0.6.85's six video FAILs.** These are the clipscreens part's five checks plus "a part ran to the
  end". 0.6.85 has no `--clip-screens` and prints its usage, the same as on testpc.
- **The PASS lists against testpc's** (the same scripts):
  - The six other suites give the same counts, all PASS.
  - In the video suite, desktop has nine PASS lines that testpc lacks:
    - the grid bar, which testpc misses on its own CPU (H-127);
    - eight uosc checks. testpc has no uosc, so they skip there (T-244).
  - Every other line is the same. The T-197 line differs only in the times printed in its name.
- **The one FAIL: the collage's frame gaps.** "While six cells play, the window's frame gaps are at
  most 33 ms" fails beside the other rigs on both binaries.

  | binary | 4 rigs (FAILs) | alone (PASSes) |
  |---|---|---|
  | 0.6.86 | 2 of 3 (75 ms; the first run's numbers were overwritten) | 3 of 3 (8.5-8.8 ms) |
  | 0.6.85 | 2 of 3 (180 and 122 ms) | 3 of 3 (8.2-8.7 ms) |

  Alone, the two binaries are equal on CPU too: 13.6-15.0 % of a core against 14.0-14.2. So the miss
  is the suite's parallel run, not 0.6.86. It is the same class as `tiles`, which runs alone for
  that reason (journal 0301). testpc's two rigs passed it in every run. It is T-243.
- **The grid bar here.** 0.6.86's medians are 116 and 99 ms in its suite runs and 100 ms alone;
  0.6.85's are 102, 105 and 100 ms. D-186's 150 holds on desktop.
- **The watched failure, on the local path.** `FLEET=0 BUDGET=1 SUITES=compare` gave 60/60 PASS
  in 10 s, then `CHECK FAIL: compare-test took 10 s, past its budget of 1 s on desktop (T-238)`,
  exit 1.
- **h128.sh's two routes on the package.** Both the scripted and the minimal route print CHECK ok
  four times, and q three times closes the window.
- **Box time:** the five planned runs took 12.6 min, against ~22 min estimated. Placing the FAIL
  took another 14 min: 7 part runs alone and 4 suite runs.

## H-127 ruled: a speed bar per box, and a NOTE against D-186 (2026-11-11)
The owner chose "A + a D-186 note" (D-295). Each box has its own row in `scripts/speed-bars.txt`:
desktop keeps D-186's 150 ms, and testpc gets 228 ms, its 182 ms alone + 25 %. The grid check reads
this box's row. A box with no row FAILs the check, naming the row. A box whose row is looser than
150 prints a NOTE when its median is over 150, so D-186's miss stays in sight. `just installed-test`
now shows NOTE lines beside PASS and FAIL, and the fleet passes `BARS` along (f24e38b, 4994e8e).
Watched, with the 0.6.86 package, `PARTS=grid`:
- testpc, its own row: PASS, and `NOTE  grid frame median 181 ms is over D-186's 150 ms (this box's
  bar 228 ms, D-295)`; 29 s by the clock, the 2 GB payload included.
- testpc, `BARS=grid_frame=100`: the check FAILs, 3/4 checks PASS, exit 1; 27 s by the clock.
- desktop (its encodes paused): PASS against 150, and no NOTE.

## How to verify
```
FORCE_FLEET=1 BUDGET=1 SUITES=compare sh scripts/installed-test.sh /usr/bin/blik
FORCE_FLEET=1 SUITES="chrome dialog video plugin ipc compare collage" sh scripts/installed-test.sh /usr/bin/blik
```
