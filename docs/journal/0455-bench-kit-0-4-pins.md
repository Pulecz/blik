# 0455 - bench_kit 0.4.0: the pins raised, benches on testpc asked of the kit

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** bench_kit:D-014 (a changed default is a new minor in 0.x), bench_kit:D-036 (a box
  run is a step of the kit's queue), bench_kit:D-082 (`fleet run` needs `--dest`)
- **Done when:** every `bench_kit.require` in blik asks for "0.4" and passes on the kit at 0.4.0;
  the next bench on a test box goes to the kit as an ask (T-369's tile measures, in its own commit).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
bench_kit's handoff of 2026-12-19: its 0.4.0 changed one default (`fleet.run()` needs a `dest`),
and in 0.x a changed default is a new minor, so `require("0.3")` now stops a bench. Sixteen
files pinned the kit (eight benches, five scripts, three spikes); each asks for "0.4" now. No
file here calls `fleet.run()`; the fleet suites (`scripts/fleet-installed-test.sh`) pass
`--dest` to the CLI already. The other half of the handoff: a run on testpc is started by the
kit as a step of one of its queues, so blik's next bench there (T-369's tile measures) is sent
as an ask with its steps, what each needs on the box, and its shortest form.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A version pin by minor.** `bench_kit.require("0.4")` refuses any kit whose minor is not 4:
  in 0.x the kit promises a minor may rename or change a default, so a bench written for 0.3
  stops loudly rather than run with a default it did not expect.

## Key files walked
- `bench/*.py`, `scripts/{chrome-test,nas-open-stamps,route-replay,tile-coldstart,url-peak}.py`,
  `spikes/{video_preview,wgpu_start,xwayland_race}/*.py` - the pin line only.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the five scripts whose pin sits inside `main()` (after their own checks) take
  "0.4" as the eleven at module level do: the same line, and `require("0.4")` passes on 0.4.0.
  **Would break if:** one of them used a kit name 0.4.0 changed; their next real run says it
  (chrome-test and route-replay run in 0.6.139's suites).

## How to verify
- Each bench that imports the kit, once in its shortest form, none refused: cli_batch, ipc_time,
  compare, manifest, tile-stress selftests pass; bench.py, chunks.py, video-bench.py and the
  three spikes get past the pin to their argument parsing.
- A slip in that pass: `scripts/route-replay.py` takes no arguments, so `--selftest` ran its full
  replay (`ROUTES=all`, 109 launches, 365 s) here, on the owner's busy PC, without the rig
  preflight. It passed 344 of 345 checks on the released 0.6.138 package. The one FAIL went
  unnamed: the script prints the failing check's name only at the end of a scrolled-off output
  and keeps no log of checks. 0.6.139's replay on testpc keeps its whole output, which names it.
  Named the same day: the replay ran here (route-replay has no fleet path; the rig preflight
  passed first), 368 of 369 on the 0.6.139 package, the FAIL `H168 buttons script: tile 2's
  pause`; that route alone passed 18 of 18. Intermittent, its cause not pinned: T-471.

## Standard feedback (optional; the standard pulls it with `make feedback`)
- Hurt: a "shortest form" asked of every consumer assumes each script has one; a script that
  ignores its arguments turns the ask into its longest run. Read a script's argument handling
  before calling it with a flag it may not have.
