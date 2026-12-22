# 0492 - the bench record is the kit's alone (bench_kit's handoff of 2026-12-22)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new (T-055's rule: one code path with every other project the kit measures)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A bench run writes down what could make two runs differ: the graphics driver, the picture decoders, each card's
BIOS. blik kept its own longer list of packages for that and its own tool to compare two records. bench_kit 0.4.4 has
both, so blik's copies are gone: `GPU_PACKAGES`, `DECODE_PACKAGES`, `graphics_extra` and the package half of the diff.
**Kept:** the card's DPM level (whether the owner holds the card's clock high, H-39) at the start and the end of a run,
and its one line after the kit's lines in the diff, because the kit leaves out what a run's start and end hold.

## Evidence
On desktop the record names 44 graphics and decoder packages, `boot_vga` and `vbios` for both cards; the diff of two
old runs (2026-11-14 and 2026-11-24) reads; the selftest has the kit's line shapes; `just bench-test` passes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the kit's list stays at least as wide as blik's was. **Would break if:** the kit drops a decoder; a
  later run would then not say that it changed.
- A script that read the old line shape (`package mesa: ...`) would find nothing; none in this repo does.

## How to verify
`python -I bench/manifest.py --selftest`; `python -I bench/manifest.py --diff A.manifest.json B.manifest.json`.
