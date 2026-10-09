# 0105 - The placement run: the swing is wgpu's `set_window`, and CPU placement does not remove it (T-057)

- **Date:** 2026-10-09
- **Commits:** this commit (the run's CSVs, manifests, log, state and verdict)
- **Tier:** 2 (docs + data)
- **Decisions:** D-116 (kept, see below); no new D-row
- **Done when:** (T-057, first half) the placement run on DP-1 names the step that holds
  the ~55 ms and whether `--cpus` moves it. **Met.** The second half, a pinned reliability
  PASS, cannot happen while the swing exists (below).

> Plain English for an owner who does not read Rust fluently.

## What ran
On DP-1, 07:34-07:47 on 2026-10-09, with the owner's go ("45 minutes, DP-1 is yours"):
- the `[placement]` run: rel-A's arguments (blik, swayimg, qView; 15 warm runs plus run 0,
  with next and idle) three times, with `--cpus big`, `small` and `all`;
- the binary was `target/release/blik` built from bf8e909 (`just bench-build`), whose
  `--verbose` prints the eight start timers of journal 0104;
- the governor was `performance`, there was no swayidle, and 26 owner canaries were alive
  after every chunk.

Each chunk took ~4 minutes, not the 10 the matrix estimates.

## blik's start, step by step (warm runs, ms)
A step's time is the difference between two neighbouring stamps. Every step but one is
flat in all 45 warm runs:
- the event loop 1-10;
- the window 0-6;
- the wgpu instance 25-33;
- eframe's integration and egui's input state 0-1 each.

Outside the device step, blik's start always adds up to 32-44 ms. The one step that swings
is `t_wgpu_instance -> t_wgpu_device`, which is egui-wgpu's `set_window`: the surface on
the window, the adapter, the device, and the swapchain configure.

| `--cpus` | fast runs | device step | slow runs | device step | which runs were slow |
|---|---|---|---|---|---|
| big (96 MB CCD) | 9 | 51-66, median 59 | 6 | 79-126, median 98 | 1, 4-8 |
| small (32 MB CCD) | 6 | 55-69, median 65 | 9 | 93-138, median 111 | 1-4, 6, 7, 11, 12, 15 |
| all (unpinned) | 8 | 51-69, median 66 | 7 | 112-127, median 117 | 3, 4, 6-10 |

(A run is slow here when the device step is 75 ms or more. Nothing falls between 69 and 79.)

## What it says
- **The ~55 ms swing is entirely in `set_window`, on DP-1 as on the headless rig (journal
  0104).** The window and the compositor's first configure take the same 0-6 ms in fast and
  slow runs, and so does the Vulkan loader.
- **CPU placement does not remove it.** Pinned to the 96 MB CCD, 6 of 15 runs were still
  slow. The 32 MB CCD had more slow runs (9 of 15) and a slower slow level, but the
  difference is within what 15 runs can show. blik's open median: big 213.9 ms, small 258.2,
  unpinned 219.7.
- **It comes in stretches of time, not at random:**
  - big: runs 1 and 4-8 slow, 9-15 fast;
  - unpinned: runs 3-10 slow, 11-15 fast.

  Something in the machine's state changes over minutes. It is not in blik's code path,
  which is the same every run.
- **The controls did not move with placement:** swayimg 160.7 / 162.7 / 162.0 ms, qView
  118.6 / 122.1 / 119.4. Their start does not touch Vulkan.
- **DP-1's fast level is ~25 ms above the headless one** (device step ~59 vs ~30). The
  real output costs a little more to set up every time; the swing comes on top of that.
  SUPERSEDED (journal 0109): with the probe waiting for the map, DP-1's step is 10-13 ms,
  as headless; the difference and the swing were both the probe.
- **Runtime power management is ruled out for both GPUs.** card0 (the CPU's integrated GPU,
  0x13c0, `control=on`) and card1 (the RX 9070 XT, 0x7550, boot_vga, autosuspend 5 s) both
  read `runtime_status=active` with `runtime_suspended_time=0`. Neither was ever suspended.
  blik picks the RX 9070 XT (RADV GFX1201, Vulkan).
- **The compares FAILED (11 flags each), as they would.** blik's medians follow the mix of
  slow and fast runs. Two flags are the kit's own gap: `blik_t_event_loop` (5 -> 3 ms) and
  `blik_t_window` (8 -> 7 ms) got no 3 ms floor, because the kit picks time metrics by name
  ("ms", "t_image", ...) and not by the `ms` unit column (bench_kit T-006).

## What this means
- **D-116 stays as ruled.** Pinning makes the rigs alike, and the small CCD looks no better
  for blik. It does not fix the swing, and D-116 never claimed it would.
- **T-054's repeat check cannot PASS while the swing exists.** Two blik chunks a few minutes
  apart get different mixes of slow and fast runs; the compare looks at medians. Either the
  cause is found and held still during a run (as the governor is), or the compare learns to
  read two modes.
- **The next split is inside `set_window`.** Two ways, the owner's choice (H-39):
  - (a) the GPU's power state at launch: a bench-side probe reads the RX 9070 XT's sysfs
    (`pp_dpm_sclk`, `gpu_busy_percent`) right before each blik start. Then one owner-run
    check pins the GPU clock high (`power_dpm_force_performance_level`, root) for a
    `[placement]`-sized run: if the slow runs vanish, the swing is the GPU waking up.
  - (b) stamps inside egui-wgpu's `set_window` (surface / adapter / device / configure), as
    a second vendored crate that leaves at O-7.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the slow runs share one cause. **Would break if:** the slow levels differ
  by chunk for a reason (big 79-126 vs unpinned 112-127). The 79 and 83 ms runs (pl-big 1
  and 8) sit between the levels; they may be a partly woken state.
- **Assumed:** stretches mean machine state, not blik. **Would break if:** blik leaves
  something behind between runs (a cache file in its scratch XDG dirs). Against it:
  - run 0, with fresh dirs, pays the clipboard cost every time (journal 0104), but its
    `set_window` was fast in pl-big (59 ms) and slow in the other two;
  - the later fast runs reuse the same dirs as the slow ones.

## How to verify
- `python -I bench/chunks.py --status placement`: 3 chunks done, 2 compares FAIL.
- `bench/results/placement.verdict.md`: the flagged rows.
- The per-run steps come from the `blik_t_*` rows of
  `bench/results/2026-10-09-desktop-placement-pl-{big,small,all}.csv` (the deltas between
  neighbouring stamps).
