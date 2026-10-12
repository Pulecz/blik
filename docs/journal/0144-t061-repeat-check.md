# 0144 - T-061 done: the DP-1 repeat check PASSes on a fresh boot

- **Date:** 2026-10-12
- **Commits:** this commit
- **Tier:** 2 (two bench runs in the matrix, their results, T-061 closed)
- **Decisions:** none new; journal 0142's finding (the drift builds up with uptime) stands
- **Done when:** (TASKS T-061) the cause is found and recorded (journal 0142), and a DP-1
  repeat check PASSes with the probe's delay within the compare rule.

> Plain English for an owner who does not read Rust fluently.

## What + why
You gave DP-1 and the box for the rest of T-061, T-076 and parity day 2 ("one plan, DP-1 and
box is yours"). The repeat check is T-060's: the same 3-viewer run (blik, swayimg, qView, 15
runs, open, next, idle) three times on DP-1, A, then B right after, then C after a 10-minute
pause, and A vs B and A vs C must PASS with swayimg and qView as controls. It FAILed on
2026-10-11 (journal 0117) because the probe's delay drifted. Now it ran 30 minutes after a
reboot, with T-076's capture time in every run (journal 0143).

Two new runs in `bench/matrix.toml`: `t061-repeat` (this check) and `parity2` (parity day
2). The kit's chunk runner finds a compare's CSVs by `*-<run>-<chunk>.csv`, so re-running
`t060-dp1` or `parity` would have pooled 2026-10-11's files with today's; H-45's way, moving
day 1 into `bench/results/parity-run1/`, would have dropped day 1 from git
(`bench/.gitignore` ignores result subfolders).

## Result
- **A vs B: PASS, A vs C: PASS** (0 flagged, 31 rows comparable each), no row marked `cap `:
  the capture held.

| run | capture max | probe_capture_ms | blik next | blik probe delay | blik open | swayimg next | qView next |
|---|---|---|---|---|---|---|---|
| A 10:36 | 13.0 | 6.2 | 23.5 | 25.7 | 149.7 | 42.9 | 27.5 |
| B 10:40 | 13.0 | 6.2 | 23.5 | 26.6 | 150.8 | 42.9 | 27.4 |
| C 10:54 (after 10 min) | 13.0 | 6.3 | 28.3 | 27.6 | 151.0 | 43.1 | 29.5 |

  (ms, warm-run medians.) blik's next in C is +4.8 ms, one refresh (5.7 ms at 175 Hz) inside
  a run IQR of 5.7 ms: S16's two groups one refresh apart (journal 0119), shown as `iqr`,
  not flagged.
- **T-061 is done:** the cause is recorded (journal 0142: the probe's capture slows as the
  machine stays up), and on one uptime band the DP-1 rig repeats.

## Two more tasks closed by the same run (2026-10-12, after the owner's H-64)
- **T-060** (done when: a DP-1 reliability run logs no 3440x1385 window, and A/B, A/C PASS):
  no titlebar window in any of the three CSVs (`grep -c 3440x1385` = 0), both PASS.
- **T-057** (done when: the placement run names the step that holds the 55 ms, then a pinned
  reliability run PASSes): the placement run named wgpu's `set_window` (journals 0105,
  0107); this run is pinned (D-116, the default `--cpus big`) and PASSes.

## What stays open
- DP-1 runs compare only within one uptime band; the bench now warns at over a day up or
  swap in use (journal 0143). The kit's preflight and compare do not know about it yet: a
  handoff asks (journal 0145).
- S16's refresh groups stay: a median can sit a refresh higher, within the IQR rule.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a fresh boot each DP-1 day is affordable. **Would break if:** a day's runs
  span a whole day of uptime; the warning then says so.
- **Assumed:** 31 comparable rows judge the rig, as on 2026-10-11 (the same chunk, the same
  rule).

## How to verify
`bench/results/t061-repeat.verdict.md`; `python -I bench/probetime.py
bench/results/2026-10-12-desktop-t061-repeat-rel-*.csv`.
