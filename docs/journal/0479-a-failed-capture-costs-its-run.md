# 0479 - a failed screen capture costs its run, not the batch

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** bench_kit D-146 and D-147 (their ids), T-174 here
- **Done when:** `python -I bench/bench.py --selftest-grab` passes its 8 cases; BENCHMARKS.md marks the numbers.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
bench_kit 0.4.3 changed its screen probe: a capture that fails is tried again after a second, and a
second failure stops the sampling until the next run. blik's bench still ended the whole batch on any
probe error. Now a run in which a capture failed is written with every row invalid and the reason, and
the next run starts the probe again. Only a screen found powered off ends the batch.

A retry that worked is no error, yet for up to 3 s nothing looked, so a picture that came then is seen
late. Such a run is invalid too, which is why the check asks for the holes in the run's own time and
not for an error.

The same handoff brings a finding: on a real screen the probe slows what it watches. blik's own
first-paint stamp came 137 ms later with it. The display batches in BENCHMARKS.md carry a mark; their
numbers stay, since the viewers ran under the same probe.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Measuring changes the thing measured:** grim in a loop makes sway copy the screen again and again,
  and a program that waits for sway's next frame waits longer.

## Key files walked
- `bench/bench.py` (`HeldRows`, `run_open_guarded`, `selftest_grab`), `bench/ipc_time.py`,
  `BENCHMARKS.md`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** DP-1 shows the same effect as testpc's screen; its size there is unknown. **Would break
  if:** a published comparison put a run with the probe beside one without; none was found.
- The CPU figures of `tile-stress.py`, `tile-ui.py` and `video-bench.py` were off by at most about 2 % of
  themselves on a 3 s window (the kit's sampler, cured in 0.4.3); no verdict here rests on that much.

## How to verify
`python -I bench/bench.py --selftest-grab`.
