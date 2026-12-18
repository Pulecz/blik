# 0440 - bench.py asks each timed key whether it reaches the viewer, before it is timed (T-435)

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** none new (bench_kit:D-129 is the kit's); row T-435
- **Done when:** a `--next` batch on the headless rig prints reach's line per viewer, and a viewer given a dead
  key on purpose reads MISSING in the CSV

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A key a viewer ignores used to leave an empty timed cell that nobody asked about: pqiv's `next` of 2026-10-13
was never measured and nothing said so (bench_kit's handoff, C-17). bench_kit 0.3 brought `reach.check`, which
sends each key once with the picture still and watches the window. bench.py now starts each viewer once
before the timed runs (condition `reach`, run 0) and sends there each key the batch times: `next` for
`--next` and `--riffle`, the cull key for `--cull` (the driver moves the culled file back, as `run_cull`
does). The result is a `reach_<key>` row, and a timed cell of a key that did not reach carries `reach: <key>
<state>`.

A launch of its own, not the first timed run: the reach key moves the picture, so a timed run that began
after it would start from picture 2.

Measured (desktop, the kit's headless rig, `--set public-camera --next --reach-only`): blik's Right reached in
16 ms, swayimg's Page_Down in 30 ms; blik given F12 (bound to nothing) read `MISSING: no change on the screen
within 1 s of the key`, an invalid row. The result files went to the session's scratchpad, not the repo.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A check, not a measurement:** reach's ms is from the key to the first capture that differs, through a
  probe that samples every 6 ms; it says the key arrived, the timed runs say how fast.

## Key files walked
- `bench/bench.py` - `run_reach`, `reach_note`, the reach launch before the timed conditions, `add`'s note,
  `--reach-only`, `--reach-key`.
- `../bench_kit/bench_kit/reach.py` - `check`, `rows`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** picture 1 then picture 2 differ enough for reach's change test (64 pixels by more than 8
  levels). **Would break if:** a set's first two pictures look alike in the probe's region; the timed next
  has the same need (D-120's squares), so the set would fail there too.
- **Assumed:** one extra launch per viewer is worth its 2 to 3 s a batch. **Would break if:** a batch with
  many viewers on a slow box; `--quick` pays it too.

## How to verify
`python -I bench/bench.py --rig headless --viewers blik,swayimg --set public-camera --next --reach-only
--no-net` prints `<viewer> reach: next (<key>) reached in N ms` per viewer; with `--viewers blik --reach-key
F12` the line and the CSV row read MISSING.
