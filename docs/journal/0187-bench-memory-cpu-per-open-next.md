# 0187 - the bench reads peak memory and CPU time at every open and next

- **Date:** 2026-10-25
- **Commits:** (this) feat(bench): peak memory and CPU time per open and next
- **Tier:** 2
- **Decisions:** D-183 (its first part; the owner split T-123 on 2026-10-25)
- **Done when:** a headless `--quick` CSV holds the four rows for blik, swayimg and qview, and the
  kit's run's numbers are in BENCHMARKS.md (T-123; the second half waits on bench_kit)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
D-183 asked the next bench_kit run for more numbers to show at the public release. The owner
split it on 2026-10-25 into four rows. This entry is the first: how much memory and CPU time a
viewer spends to open a picture and to step to the next one. `bench/bench.py`, blik's own
script that bench_kit runs on the fleet, so far kept only idle CPU and resident memory after the
viewer sat still. It now reads two more things the moment its screen probe sees the picture:
- the peak memory (VmHWM) of the viewer's process tree, so far: `open_vmhwm`, then after the next
  key `next_vmhwm`;
- the CPU time the tree has used: `open_cpu_ms` from the spawn to the picture, `next_cpu_ms` from
  the key to the next picture.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **The process tree.** Some viewers start helper processes (Loupe's glycin loaders run in
  sandboxed children). `/proc/<pid>/task/<tid>/children` lists each thread's children, so the
  script walks down from the viewer's pid and sums every process it finds.
- **VmHWM and CPU ticks.** `/proc/<pid>/status` holds VmHWM, the most memory the process ever held;
  `/proc/<pid>/stat` holds its user and system CPU time and that of its children that already
  ended (cutime, cstime), in ticks of 10 ms. A child that ended before the read keeps its CPU in
  its parent's count, but its peak memory is lost.
- **CPU in ms, not s.** The bench's tables print whole numbers, so CPU seconds would read 0; the
  same quantity goes in as milliseconds.

## Key files walked
- `bench/bench.py` - `tree_pids`, `tree_usage` (new); `run_open` reads right after the picture is
  detected; `run_next` reads before the key and after the next picture; the quick tables.
- `bench/plot.py` - the four metrics in its table and chart list; the two memory rows in MB.
- `bench/README.md` - what the four mean.

## Measured (the check, not for publication)
`bench.py --rig headless --quick --force` on desktop, 2026-10-25: the 1-minute load was 3.3 from
the owner's own programs, so the preflight refused and the run was forced; it checks that the
rows exist, not their values. 44 of 44 rows valid (blik, swayimg, qview; first run + 10 warm),
one process per viewer, next's peak never below open's. Warm medians, for the shape only: peak at
open blik 237 MB, swayimg 213, qview 314; after next blik 358, swayimg 215, qview 417; CPU per open
blik 140 ms, qview 180, swayimg 380; per next qview 50, blik 55, swayimg 145. The files were not
kept. The owner, the same day: bench_kit gives the proper numbers; desktop reruns only when the
owner says the box is free.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the contender keeps the pid the bench started (under `--no-net` too). **Would
  break if:** a viewer forks and its parent exits (a launcher script): the tree would be empty and
  the row reads "gone". **DESIGN bet:** D-183.
- **Assumed:** 10 ms ticks are fine enough. **Would break if:** a next costs under 20 ms of CPU;
  the medians of 10 runs then move in steps.
- **Assumed:** VmHWM read a few ms after the paint is the open's peak. **Would break if:** a
  viewer allocates a lot right after its first paint (preloading); that lands in the open row.

## How to verify
- `python -I bench/bench.py --rig headless --quick` (on a quiet box) prints "peak memory at
  open", "CPU per open", "peak memory after next" and "CPU per next" tables per viewer.
