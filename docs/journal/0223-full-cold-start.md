# 0223 - A cold start with the page cache dropped: blik, swayimg and qView (T-145, B-49)

- **Date:** 2026-11-05
- **Commits:** 9d3709b (the bench code), (this commit)
- **Tier:** 2 (a recorded benchmark; the bench code was tier 1)
- **Decisions:** D-183 (the bench's open questions split into T-145 .. T-147),
  bench_kit:D-040 (headless numbers stand in for blik's timers, never for a screen's times)
- **Done when (TASKS T-145):** a full-cold row per viewer with binary, libraries and shader
  cache cold, in BENCHMARKS (the owner, 2026-11-05: blik, swayimg and qView now; all 12
  viewers maybe in the big benchmark before v1.0).

> Plain English for an owner who does not read Rust fluently.

## What + why
The bench's first open of a viewer (run 0, "first-run") already starts with empty config and
cache folders, but the files it reads (the program, its libraries, the GPU driver, the
picture) are still in the kernel's page cache from earlier runs. The first open after a
reboot, or after a day of other work, reads them from the disk. The full-cold condition
drops the page cache before each open (root: `sync; echo 3 > /proc/sys/vm/drop_caches`, so
it is the owner's run) and, since 9d3709b, gives every run a fresh empty cache folder, so
the shader cache is cold in every run, not only in the first.

## Measured (B-49; desktop headless, the owner's run, H-92 step 3)
`BLIK_BIN=/usr/bin/blik python -I bench/bench.py --rig headless --viewers blik,swayimg,qview
--set public-camera --full-cold --full-cold-sudo --full-cold-runs 5 --runs 0 --tag t145`,
blik 0.6.56 (the package), swayimg 5.7, qView 7.1, the picture cc0-camera-01.jpg (4864 x
3648, 7.2 MiB). load1 1.60 at the start (heal and the archive job paused), gpu busy 0.17
with no foreign load, sandbox drift 0, the owner's terminals alive. bench.py warned: up 7.4
days with 8188 MB swapped, and the running kernel is not the installed one. One first-run
open and 5 full-cold opens per viewer, all 18 valid. CSV
`bench/results/2026-11-05-desktop-public-camera-headless-t145.csv`. Medians, ms:

| | blik 0.6.56 | swayimg 5.7 | qView 7.1 |
|---|---|---|---|
| window mapped, first-run (page cache warm) | 31.8 | 117.3 | 86.2 |
| window mapped, full-cold | 125.1 | 211.3 | 148.5 |
| picture on screen, first-run | 90.7 | 148.7 | 176.6 |
| picture on screen, full-cold | 187.4 | 247.7 | 235.2 |
| full-cold range (5 runs) | 184.6-197.0 | 240.4-249.3 | 234.4-247.9 |
| what the cold page cache adds | +97 | +99 | +59 |
| CPU time to the picture, full-cold | 110 | 310 | 180 |
| peak memory (VmHWM) at the picture, full-cold | 124 MiB | 230 MiB | 308 MiB |

- **blik shows the picture first cold too:** 187 ms against qView's 235 and swayimg's 248.
  Its lead over swayimg holds (58 ms first-run, 60 cold); over qView it shrinks (86 -> 48
  ms), because qView's cold cost is the smallest of the three (+59 ms; why is not measured
  here).
- **Where blik's 97 ms go,** from its own stamps (first-run -> full-cold median): blik's own
  start up to the toolkit (`t_run_native`) 0 -> 13 ms; the toolkit's start up to blik's app
  (`t_app_new`, the GPU driver's libraries read from the disk) 19 -> 69 ms; the decode 41.3
  -> 52.2 ms (the picture read from the disk). The window maps 93 ms later; about 30 ms of
  that lies outside blik's stamps (before `main`, the loader reading the binary and its
  libraries, and after `App::new`, the first frame's commit), not split here (UNVERIFIED).
- The cold runs agree with each other within 12 ms per viewer; the first-run column is one
  open per viewer.
- All 12 viewers cold: the owner's "maybe" for the big benchmark before v1.0, not a row now.

## Concepts explained
- **The page cache.** Linux keeps the contents of files it has read in spare memory, so a
  second read comes from memory, not the disk. `drop_caches` empties it (root only); the
  next open reads every file again. It cannot drop pages a running program has mapped: the
  libraries the rig's own sway and X server use stay in memory.
- **The shader cache.** The GPU driver (Mesa) compiles the small programs a window draws
  with and keeps them under `XDG_CACHE_HOME`; with an empty folder it compiles them again.

## Key files walked
- `bench/bench.py` - `run_open`'s full-cold branch: the empty cache folder per run, the
  `--full-cold-sudo` line.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** dropping the page cache makes the open read what a first start after a reboot
  reads. **Would break if:** a library the viewers share with running programs stays in
  memory; it does for what the rig's sway and X server map (Mesa's drivers at least), so
  these are a cold viewer on a running desktop, not a cold boot. How much stays: not
  measured (`fincore` on the libraries would say).
- **Assumed:** a week's uptime and 8 GB of swap do not move headless times. **Would break
  if:** the probe's capture time drifts as it did on DP-1 (journal 0142); here it was 5.5 ms
  median, as on a fresh boot, but compare B-49 only with runs of the same uptime band.
- **Assumed:** desktop's NVMe stands for a user's disk. **Would break if:** the fleet's
  slower disks (or a spinning one) order the viewers differently; not asked of bench_kit
  (root on every box).

## How to verify
- The owner's command above (sudo asks once per its timeout); the CSV's `full-cold` rows.
