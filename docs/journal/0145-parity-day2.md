# 0145 - H-45: parity day 2 on a fresh boot, the kit's verdict preview

- **Date:** 2026-10-12
- **Commits:** this commit
- **Tier:** 2 (a bench run and its results; no code)
- **Decisions:** none here; the parity ruling is bench_kit's (O-1, bench_kit:D-015, D-024)
- **Done when:** (H-45) day 2's three DP-1 chunks and their headless twins run, with each
  run's capture time recorded on both rigs (T-076); the kit's `tools/parity.py` previewed
  over day 2 and over both days; the paths sent to the kit.

> Plain English for an owner who does not read Rust fluently.

## What + why
bench_kit asks whether a number measured on its headless sway (no screen) can stand in for
the same number on your DP-1. Day 1 ran on 2026-10-11 (journal 0114); the kit ruled day 2
waits until T-061 is answered and each run carries its capture time (bench_kit:D-024,
D-025). Both happened today (journals 0142-0144), on a machine rebooted at about 10:06.

Day 2 ran as its own run `parity2` (same chunks as `parity`, so day 1's CSVs stay where they
are; journal 0144), 10:59-11:42: `p-rel` (blik, swayimg, qView, 15 runs, idle), `p-g80` (all
twelve viewers, 20 runs), `p-gallery`, each followed at once by its headless twin. 43
minutes, not the 2 hours the chunks' estimates add up to.

## Result
The kit's compare per twin pair: rel FAIL (3 flagged of 37 comparable rows), g80 FAIL (7 of
60), gallery PASS (19). The capture held on every pair (5.1-6.6 ms a run on both rigs);
three first-run rows of Loupe were marked `cap ` (11.3 against 5.6 ms) and not judged.

The kit's per-metric verdict over day 2 (`tools/parity.py`, strict: one flagged contender
fails the metric):
- **PASS:** every blik internal timer (`blik_t_*`, decode, scale, upload), `idle_cpu`,
  `idle_gtt`, `idle_vram`, and `probe_delta_internal` (blik's own frame against the probe).
- **FAIL:** `idle_rss` (qView +5.3 % headless), `next_t_image` (qView +14.6 %, oculante -7.8
  %), `open_t_change` (qView, imv +107 %, Loupe, pqiv), `open_t_image` (Geeqie -8.1 %),
  `open_t_map` (Geeqie, Loupe).

Over both days the screen times FAIL wider, and `probe_delta_internal` too: day 1's DP-1
side ran at 2.5 days up (capture 17-18 ms, journal 0142) and its CSVs carry no capture
metric, so its slow screen times are judged. Day 1 is the uptime-confounded day; day 2 is
the clean read.

## What it means (for the kit to rule)
On one uptime band, the headless rig stands in for DP-1 on blik's own timers, idle CPU and
graphics memory, and blik's probe delay. It does not stand in for other viewers' screen
times or idle memory: imv's first change is about twice as slow headless on both days (47.8
against 99.0 ms today, 57.9 against 101.2 on day 1), a difference in the rigs, not in noise.
The ruling and its DESIGN rows are bench_kit's; the handoff carries the paths and this
preview.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** day 2 on a fresh boot is the representative DP-1 day. **Would break if:** the
  kit wants both days equal; then day 1 needs a re-run on a fresh boot.
- **Assumed:** pinning held on both rigs as on day 1 (D-116; the same chunks and arguments).

## How to verify
`bench/results/parity2.verdict.md`; `python -I ../bench_kit/tools/parity.py` with the six
day-2 CSVs as `A1 -- B1 -- A2 -- B2 -- A3 -- B3` and `--skip
open_ncc_fit,idle_vram_dev_delta`.
