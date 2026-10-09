# 0110 - blik's compare is bench_kit's now: one rule in one place (T-057, T-055)

- **Date:** 2026-10-09
- **Commits:** this commit; bench_kit 68033ff + 458a2e5 (0.1.4)
- **Tier:** 2 (bench code: 2 files, ~180 lines, most of them deleted)
- **Decisions:** bench_kit:D-009 (amends bench_kit:D-008)
- **Done when:** `bench/compare.py` runs the kit's compare; `just bench-test` passes through
  it; `bench/chunks.py` requires bench_kit 0.1.4; the night's rel-A vs rel-B reads PASS.

> Plain English for an owner who does not read Rust fluently. No Rust changed.

## What + why
The kit's compare learned three things in 0.1.4 (its journal 0004, T-006):
- a row flags only when its shift is also bigger than the run-to-run spread (the larger
  IQR);
- a compare with too few runs says NOT COMPARABLE, never PASS;
- time metrics are known by their `ms` unit.

blik had two compares: the kit's, used by the chunk runner for every verdict file, and its
own 155-line copy in `bench/compare.py`, used from the shell. Two copies would give two
answers for the same CSVs. `bench/compare.py` now hands everything to the kit's: the same
usage, `--selftest`, `--skip`, and the exit codes 0 PASS / 1 FAIL / 3 NOT COMPARABLE. This
is the compare part of T-055 (no kit part copied in bench/).

## What the new rule says about 2026-10-09 (bench_kit journal 0004 has the full table)
- **The night's repeat check (rel-A vs rel-B): PASS.** Its three flags were control shifts
  inside their spread.
- **rel-A vs rel-C still FAILs**, on blik's start swing: real data, the old probe's doing
  (journal 0107).
- **parity-gallery is NOT COMPARABLE** (3 vs 5 runs), not a PASS.
- **The probe fix (gpu-auto vs probecheck) still flags 15 rows**: a real change is not
  hidden.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the kit's results loader reads blik's older CSVs (the `viewer` column of
  2026-08/09). **Would break if:** an old file lacks the `unit` column. Then the name rule
  picks the time metrics, as before (`compare.is_time`).
- **Risk:** blik now needs `../bench_kit` (or `BENCH_KIT`) for a shell compare too, not only
  for chunk runs and the headless rig. The error names the path.

## How to verify
- `just bench-test`: the kit's selftest runs through `bench/compare.py`.
- `python -I bench/compare.py bench/results/2026-10-09-desktop-overnight-rel-A.csv --
  bench/results/2026-10-09-desktop-overnight-rel-B.csv --controls swayimg,qview`: "0
  flagged -> PASS", exit 0.
