# 0350 - The cull loop measured: key, file moved, next picture (T-067 part 3, B-80)

- **Date:** 2026-11-14
- **Commits:** (this) bench.py `--cull`, viewers.toml's cull keys, bench/README, DESIGN 33, B-80
- **Tier:** 2 (a new measurement)
- **Decisions:** D-131 (T-067's measurements), D-107 (file work off the window thread)
- **Done when:** (T-067, per measurement) a method note in bench/README, its selftest, a first
  headless run, a BENCHMARKS table

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Culling is blik's reason to exist (D-169): look, press a digit, the picture goes to its folder,
the next one shows. The bench timed opening and "next" for years but never the cull itself.
`bench.py --cull` now does, on every warm run:
- the viewer starts with a config the driver writes: blik's bench seed plus `[cull]
  arm_on_start = true` (the digits move without pressing `c` first) and `[targets] 1` = an empty
  folder under the bench's scratch, on the same disk as the picture copies, so the move is a
  rename, as a cull into a sibling folder is;
- after the usual dwell and the focus check, the driver presses `1` and times two things:
  until the file is gone from the folder and present in the target (both names polled every
  millisecond, which is what a file manager would see), and until the next picture's content
  is on screen (the same screen probe as "next");
- then the driver moves the file back, before the bench's sandbox check, which would
  otherwise count it as drift and rebuild the folder.

First run, blik only, 10 warm runs on the headless rig (B-80): the file is moved 25 ms after
the key, and the next picture is on screen 27 ms after it. In one run the next picture was
on screen 2 ms before the file had moved. That is expected: since T-049 the move happens
on a worker thread (D-107), so the window shows the next picture as soon as it has it.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Polling a rename:** a rename on one filesystem is atomic: the old name and the new one
  never both exist. The driver checks "old gone AND new present" in a 1 ms loop; the moment
  that holds is the move's time, within a millisecond.
- **The sandbox check:** bench.py works on copies and fingerprints every file before and after
  each run. A viewer that changed anything is caught and the copies are rebuilt; that is why
  the driver puts the culled file back itself, by the same rename in reverse.

## Key files walked
- `bench/bench.py` - `cull_setup` (the run's config and target), `run_cull` (key, the two
  times, the CPU), `wait_moved` / `restore_culled`, `--selftest-cull` (in `just bench-test`).
- `bench/viewers.toml` - blik's `cull_cmd`, `cull_key`, `cull_config`.
- `bench/README.md` - the method note; the safety line now allows a digit in a `--cull` run.
- `DESIGN.md` section 33.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a rename on one disk is the case worth timing. **Would break if:** culls go to
  another disk or a NAS mostly; then the copy dominates and the time is the disk's (DESIGN 33's
  "Against").
- **Assumed:** headless numbers stand for blik's own timing, not for screen times
  (bench_kit:D-040). **Would break if:** DP-1's compositor adds a different delay to the next
  picture than the headless sway does; a DP-1 run is a kit run (owner's go per run).
- **Not yet:** other viewers. Each needs its own move key and folder setting read first (swayimg's
  `exec` binding, the GUI viewers' move-to-folder actions; UNVERIFIED which move without a
  dialog), so T-067's part 3 stays open for them.

## How to verify
- The run's own output: bench/results/2026-11-14-desktop-public-camera-headless.csv (its
  `cull_moved_ms`, `cull_t_image`, `cull_cpu_ms` rows), `.manifest.json`, `.packages.txt`.
- `python -I bench/bench.py --selftest-cull`: "cull selftest: ok".
- `python -I bench/bench.py --rig headless --set public-camera --viewers blik --runs 10 --cull`:
  ten "cull moved N ms, next on screen M ms" lines and "sandbox: 0 drift event(s)".
