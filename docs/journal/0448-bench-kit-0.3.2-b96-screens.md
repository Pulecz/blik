# 0448 - bench_kit's reply: B-96 on the boxes' screens, six testpc columns stand, 0.3.2 taken (T-417, T-434)

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** bench_kit:D-135 (a fit scoped to conditions), bench_kit:D-136 (the caller's CPU set)
- **Done when:** T-434: the kit's answer taken (the fit line in every batch with the gallery conditions left
  out; the contender check under every `--cpus`) or declined in the report back. T-417: a B-n with a verdict
  per machine and output by the stated rule, sent back by handoff.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
bench_kit answered blik's handoff of 2026-12-14 (with the asks of 2026-12-18) by `bench_kit_handoff.md`
(sha256 6d16ba39...). Applied here:
- **B-96 on the boxes' own screens** (kit T-174): `bench/tile-stress.py --rig display` on 0.6.136's bench
  build, each window full screen. testpc on DP-1 at 2560x1600, exarch's virtual connector (a fake EDID: the
  GPU scans out a real mode, nobody sees it): H.264 SMOOTH up to 25 tiles, HEVC up to 16, the headless verdict
  on a screen. laptop on its own 1920x1200 panel: both codecs SMOOTH up to 16, not at 20, its CPU the limit.
  The four CSVs are copied into `bench/results/` (2026-12-19-testpc- / -laptop-tile-stress-display and their
  -sanity runs). yoga3050 is off the fleet (exarch:D-107).
- **The six testpc columns stand** (B-46, B-47, B-51, B-54, B-57, B-60): T-414 had asked whether they came
  from the 2560x60 window bench_kit's private rig drew on testpc up to 0.2.61. They did not: each was a
  screen-on run on testpc's own sway (`--rig display`, `fleet --display on`), which never starts that rig
  (kit journals 0156 and 0189).
- **T-434, both additions of bench_kit 0.3.2 taken** with `require("0.3.2")`: bench.py writes its fit line in
  every batch, scoped to the single-picture conditions (`first-run, warm, file-cold, full-cold`), so a
  gallery batch's single-picture opens are guarded again and its grid rows are judged as before the fit; and
  `check_contender(pid, private_home=False, cpus=...)` reads the contender's CPUs against the bench's own set
  under every `--cpus`, not only `big` (all CPUs when the contenders run unpinned).
- **The `# mode:` header under `--rig display`:** tile-stress.py wrote its headless default (1920x1080) there;
  it now says the screen's size is in the `window_w` / `window_h` rows.
- **The knee on testpc** that neither the window's CPU nor the GPU's graphics busy explains (both fall past
  25 H.264 tiles) stays UNVERIFIED in B-96: the video engine, which `gpu_busy_percent` does not count, or
  the helpers' start.

## Concepts explained (Rust / Wayland / GPU / terminal)
- A fit line (bench_kit:D-133) marks a viewer's screen times untrusted when its picture did not match the
  reference (it showed another picture). A grid of thumbnails never matches one picture, so before 0.3.2 the
  line had to be left out of gallery batches entirely; the scope names which conditions it covers.
- CPU affinity: the set of cores a process may run on. bench.py pins each contender to one L3 domain
  (`--cpus big|small`) so cache sharing does not differ between contenders; the kit now checks that set.

## Key files walked
- `bench/bench.py` - `require`, the `fit` rig field, `spawn`'s `check_contender`.
- `bench/tile-stress.py` - the CSV header's `mode`.
- `BENCHMARKS.md` - B-96's row, the six columns' T-414 note.
- `bench/results/2026-12-19-*-tile-stress-display*.csv`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** bench.py's condition names are the four single-picture ones and the two gallery ones.
  **Would break if:** a new condition is added without joining the fit line's list: its rows are judged
  without the fit, silently.
- **Assumed:** testpc's virtual connector times frames as a monitor would (57.7 Hz scanout). **Would break
  if:** the fake EDID's mode paces presents differently from a panel; laptop's real panel agrees in kind.

## How to verify
- `just bench-test` passes.
- `python -I bench/bench.py --rig headless --viewers blik --set public-camera --runs 1 --gallery
  --gallery-runs 1 --cpus small --no-net --tag t434` (desktop, 1 min 41 s): the CSV header reads
  `# fit: open_ncc_fit 0.95: open_t_image, next_t_image: first-run, warm, file-cold, full-cold`; the
  manifest's `rig_isolation` reads `{"checked": 4, ..., "cpus": {"8-15,24-31, the caller's": 4}}`
  (the run's files kept in bench/scratch/t434/, not in results).
- The display CSVs read row by row (condition, run = tile count, `drop_pct_max`): the numbers in B-96.
