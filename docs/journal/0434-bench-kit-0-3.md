# 0434 - The benches on bench_kit 0.3: pins, the fit line, the contender's network read back

- **Date:** 2026-12-18
- **Commits:** `this commit`
- **Tier:** 2
- **Decisions:** none new (bench_kit:D-125, D-127, D-133 are the kit's); rows T-434 (two asks of the kit), T-435
  (bench_kit.reach)
- **Done when:** no `bench_kit.require("0.2...")` is left, bench.py's CSV carries the `# fit:` line in a batch
  without `--gallery`, its own NO_NET launch is read back by the rig, and each bench runs once in its shortest form
  (the runs are this plan's batched step: `bench.py --quick`, `video-bench.py --quick` on testpc)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
bench_kit 0.3.0 changed defaults (a new minor), and `bench_kit.require("0.2")` refuses it, so every bench and every
script that drives blik through the kit stopped at its first line. chrome-test is one of them, and it runs in
`just installed-test`: the next release's checks were blocked until the pins moved.
- **Pins:** 15 files, bench/*.py, five scripts and three spikes, now `require("0.3")`. The spikes get the pin only:
  they are not rerun (spike code is never promoted, nothing needs them).
- **The fit line:** bench.py's CSV header gets `# fit: open_ncc_fit 0.95: open_t_image, next_t_image`. The kit's
  compare, parity and report then leave a viewer's screen times unjudged when its median fit is under 0.95: the
  screen showed another picture. The kit found that both screen-time FAILs of the parity run 2 (2026-10-12) were of
  another picture. The line is left out of a `--gallery` batch: there the screen is a grid, its fit against the
  reference picture reads 0.35 for every viewer, and the kit's line cannot be scoped to conditions, so it would
  silence every gallery time. T-434 asks the kit for a scope.
- **The contender check:** bench.py starts its viewers itself, behind the kit's NO_NET wrapper when `--no-net` is
  given. The kit cannot see such a start, so it never checked the promise. Now, on the headless rig, the rig reads
  the started viewer's network namespace back (loopback only) and counts it in the manifest; a viewer with a network
  stops the batch. HOME is the bench's own on purpose (each viewer's scratch XDG dirs), so the home claim is off.
  The rig's CPU read uses its own "big" set, so the check runs only under `--cpus big` (the default); T-434 asks the
  kit for the bench's own set.
- **Not taken:** `probes.frames.FrameProbe` (opt-in; its times do not compare with the region probe's, so taking it
  is a new baseline, and nothing here needs it now), `bench_kit.reach` (T-435).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Normalized cross-correlation (NCC):** how alike two grey pictures are, from -1 to 1, whatever their brightness;
  bench.py computes it between the screen at the moment it calls "picture shown" and the reference picture. 0.95 and
  over means the right picture; a grid of thumbnails against one picture reads about 0.35.
- **A network namespace:** a process's own set of network devices; the kit's NO_NET wrapper gives the viewer one with
  only the loopback, and the check reads `/proc/<pid>/ns/net` to prove it is not the machine's.

## Key files walked
- `bench/bench.py` - the header dict `self.rig` (each key a `# key: value` line in the CSV) and `launch()`.
- `../bench_kit/bench_kit/compare.py` (`parse_fit`, `judge`) and `rig.py` (`check_contender`) - read, not changed.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** CPU figures in earlier video-bench CSVs for a player that starts helper processes may read too high
  (the kit's `cpu_pct` fault, every version before 0.3.0); blik and mpv run as one process and are not touched.
  **Would break if:** a comparison against an old CSV is read as a CPU change; read such a pair as "before the fix".
- **Assumed:** a `--gallery` batch's single-picture opens stay guarded by nothing until T-434. **Would break if:** a
  gallery batch is used to judge a single-picture open time without reading its fit column by hand.

## How to verify
`grep -rn 'require("0.2' bench scripts spikes` prints nothing; the copies of two 2026-11 CSVs with the line added
went through `../bench_kit/tools/compare.py`: the gallery rows read `fit` (0.346 / 0.343, under 0.95: not judged),
the others are judged as before.
