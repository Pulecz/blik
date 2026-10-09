# 0103 - Every contender on the same CPUs: `--cpus` (D-116, T-057)

- **Date:** 2026-10-09
- **Commits:** this commit; the correction before it a3c6094; bench_kit 2d9f45e (0.1.3)
- **Tier:** 2
- **Decisions:** D-116
- **Done when:** (this step of T-057) `bench.py --cpus big|small|all` pins each contender
  before it starts, on both rigs; the set is read back from the started process; the CSV
  header and the manifest record it; `bench/matrix.toml` has the `[placement]` and
  `[parity]` runs and the unpinned chunk in `[reliability]`; a headless smoke shows the
  read-back.

> Plain English for an owner who does not read Rust fluently. No Rust changed here; the
> bench driver is Python.

## What + why
The night of 2026-10-09 failed its repeat check because blik's toolkit start had two modes
on DP-1 (journal 0102). That journal blamed CPU placement: it said the headless rig pins its
viewers and the DP-1 path does not. That was wrong. bench.py starts every viewer itself on
both rigs and never used the kit's pinning, so nothing was pinned anywhere (a3c6094 corrects
the docs). The owner kept the pinning policy anyway (D-116). This commit implements it.
- **`--cpus`**:
  - `big` (the default) pins every contender to the CCD with the 96 MB L3 (CPUs 0-7, 16-23);
  - `small` pins to the 32 MB one (8-15, 24-31);
  - `all` pins nothing.

  The two CPU sets come from the kit's `rig.ccds()`, read from sysfs, not typed in. A
  machine with one cache domain runs unpinned and says so.
- **Pinned before the program starts.** Python's `preexec_fn` runs in the child between fork
  and exec. The affinity set there holds for the viewer and every thread and helper it
  starts. `NO_NET`'s `unshare` / `sh` / `setpriv` chain inherits it too.
- **Read back.** Right after the start, bench.py asks the kernel which CPUs the new process
  may use. A mismatch kills that process group and stops the batch. The night's mistake was
  a claim nobody checked; this one is checked on every launch.
- **Recorded.** The CSV header gets a `# contender_cpus:` line. The manifest gets
  `contender_cpus` {mode, cpus, driver: unpinned}, so a compare between a pinned and an
  unpinned run lists the difference under "rig differences".
- **The driver stays unpinned.** The kit's docstring said the driver ran on the other CCD;
  nothing ever did that (bench_kit f3fe3aa corrects it). Pinning the driver would also pin
  the headless rig's own sway, which the driver starts, and the DP-1 rig's sway is the
  owner's. That would add a difference between the rigs, not remove one.

## The runs in bench/matrix.toml
- **`[placement]` (~30 min, DP-1, its own go):** rel-A's arguments three times, with `--cpus
  big`, `small` and `all`, plus two compares (big vs all, small vs all) that mark nothing.
  Read together with blik's eframe start timers (the next commit, journal 0104), it names
  the step that holds the ~55 ms and tells whether placement moves it.
- **`[parity]` (~2 h):** bench_kit O-1 again, done properly:
  - every DP-1 chunk has a headless twin with the same arguments (the night's twins
    differed);
  - both rigs are pinned the same way;
  - the compares skip `open_ncc_fit` and `idle_vram_dev_delta` with the kit's new `skip`
    (0.1.3, its journal 0003). These two are shown but never flagged, because they differ
    between rigs by nature.
- **`[reliability]`** gains `rel-blik-unpinned`: blik alone, unpinned, the spread a user
  sees (D-116's "one unpinned blik chunk per batch").
- `[overnight]` stays as it ran; a rerun of it would now be pinned (the matrix header
  says so).

## The night's blik binary
`target/release/blik` was built at 03:59 on 2026-10-08:
- after v0.6.24 (50b8012, 03:20) and 598b57d (03:46);
- before 5b2fb81 (05:00), whose main.rs change only adds `--selftest-decode`, a headless
  check that opens no window.

So the night measured the GUI of the v0.6.24 tree. The manifest's `binary_sha256` names the
exact file.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** pinning at exec reaches every thread that matters. **Would break if:** a
  contender sets its own affinity, or hands work to a process it did not start (a D-Bus
  activated service or the compositor). The compositor is not ours on DP-1 and is the
  driver's child headless; neither is pinned.
- **Assumed:** the 96 MB CCD is the fair place for every viewer. **Would break if:** a
  viewer is faster on the 32 MB CCD's higher clocks. Then `--cpus big` favours cache-heavy
  starts like blik's, and the placement run shows it as pl-small beating pl-big for that
  viewer. D-116 accepts this; the unpinned chunk keeps the user's view.
- **Assumed:** the driver unpinned does not compete with pinned contenders. **Would break
  if:** the probe's capture work lands on the contenders' CCD and moves their numbers. The
  scheduler's `frequency` mode steers new work to the 32 MB CCD; not measured.

## How to verify
- `python -I bench/bench.py --rig headless --no-net --set g80-jpeg --viewers blik,swayimg
  --runs 2 --cpus small --tag smoke` (no display taken). The log shows `pin check: ...
  small: 8-15,24-31 (L3 32 MB)`; the manifest's `contender_cpus` has mode `small`. Ran
  2026-10-09, rc 0, 25 owner canaries alive; its outputs were deleted.
- `python -I bench/chunks.py --status placement`: 3 chunks + 2 compares, about 30 min.
- `just bench-test`.
