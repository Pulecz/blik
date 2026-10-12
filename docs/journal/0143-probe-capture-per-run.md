# 0143 - T-076: the probe's capture time per run, declared for the kit's compare

- **Date:** 2026-10-12
- **Commits:** this commit
- **Tier:** 2 (bench code)
- **Decisions:** bench_kit:D-025 (screen times judged only where the capture held),
  bench_kit:D-024
- **Done when:** (TASKS T-076) a headless chunk's CSV carries `probe_capture_ms` and the `#
  capture:` header, and the kit's compare reads them without `--capture`.

> Plain English for an owner who does not read Rust fluently.

## What + why
The probe times a picture with one whole `grim` run per sample, so a slower capture adds to
every screen time (journal 0122), and the capture slows with uptime (journals 0139, 0142).
The kit ruled (D-025) that a screen time is only judged where the capture held; for that it
needs the capture time of each run, declared in the CSV.
- **`probe_capture_ms`:** each viewer launch (a run) now gets a row with the median `grim`
  duration of all its samples (open, next, zoom; the probe is paused while a window maps and
  during idle), `n=` samples in its note. The old per-row `probe_period_max` (the longest of
  the last 50) stays in the notes.
- **The header:** every CSV starts with `# capture: probe_capture_ms: open_t_image,
  open_t_map, open_t_change, next_t_image, probe_delta_internal`. The kit's compare then
  shows both capture medians beside each of those rows and marks a row `cap ` (shown, not
  judged) when the capture moved over 3 ms between the sides.
- **The uptime line:** a batch on a machine up for more than a day, or with swap in use,
  logs a WARNING that DP-1 screen times drift with uptime (journal 0142).
- **A fix on the way:** since c50e37d (the O-13 stamps), the loop that adds blik's start
  stamps reused the name `note`, so every later blik row of a run (next, idle, zoom) carried
  the last stamp's description instead of the run's own note (a relaunch notice, for one).
  Values were never touched. The loop variable is `desc` now.

## Results
`t076-check` (headless, blik and swayimg, 5 runs, twice): both CSVs carry the header and 12
`probe_capture_ms` rows (5.0-5.2 ms headless); `compare hl-ab: PASS - 0 flagged, 23 rows
comparable`, each screen row with `(capture A 5.1 B 5.2 ms)`, no `--capture` given. blik's
next rows carry the run note again. `just bench-test` passes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the median over a whole run stands for the capture that timed its pictures.
  **Would break if:** a run's captures are bimodal (fast while still, slow while drawing);
  the median then sits between the two.
- **Assumed:** the per-run disturbance rows (optional in T-076) are not needed for parity
  day 2: the chunk runner already records foreign cores per chunk.

## How to verify
`python -I bench/chunks.py --run t076-check --redo --keep-going` (headless, about 2 minutes)
and read `bench/results/t076-check.verdict.md`.
