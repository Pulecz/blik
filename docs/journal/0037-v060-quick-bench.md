# 0037 - v0.6.0 quick bench (H-2) + the image-matrix task

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2 (measurement result; the CSV is over the tier-1 line bound)
- **Decisions:** D-049
- **Done when:** the owner's quick-run numbers are in BENCHMARKS.md with a gate verdict per
  metric; H-2 deleted; what the run did not cover has a TASKS row.

> No code changed. The owner ran the bench; this entry files the result.

## What + why
D-049 ruled that v0.6.0 gets the three-viewer `--quick` run instead of the 45-minute
twelve-viewer batch. The owner ran it (the first try was refused by bench.py's own load
preflight: 1-minute load 2.19 against a limit of 2, the right call - background load skews
every timing). Result, against the last quick run before v0.5: next-image 34 ms (gate 45,
PASS, still faster than swayimg and qView), open 252 ms (gate 241, INCONCLUSIVE: +7 ms
inside the run-to-run spread, as in 0.4.2), RSS 213 MB (down from 253), idle 0.0%. So the
v0.5 / v0.6 features did not cost the hot path. Table: BENCHMARKS.md "Regression preset".

Two things the run could not show became T-022: idle CPU with the tree panel open (quick has
no panel mode) and any format other than 16 MP camera JPEG. The owner asked why the bench
uses only the G80 photos; the honest answer is that the quick run is a hot-path regression
check and one set is enough for that, but the v1.0 full run needs sizes (small to 50+ MP),
formats (AVIF, HEIC, GIF, SVG next to JPEG / PNG / WebP) and a big folder. A display-free
decode pass over such a set would have caught T-001, where every AVIF failed for four
releases.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a release build of the tagged tree stands in for the 0.6.0 package (bench.py
  launches `target/release/blik`). **Would break if:** the package build differs (features,
  flags) - the package adds `--features heif`, which does not touch the JPEG path measured.
  **DESIGN bet:** D-049.

## How to verify
- `python bench/plot.py bench/results/2026-10-06-desktop-quick.csv --out <dir> --table <file>`
  reproduces the tables above (checked 2026-10-06).
