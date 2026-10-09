# 0108 - The bench's probe waits for the window to map (D-117, T-057)

- **Date:** 2026-10-09
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-117 (owner, H-41: "a")
- **Done when:** the probe captures nothing from a launch until its window maps, on both
  rigs; the manifest says so; a headless smoke shows blik's `set_window` near the 10-12 ms
  spike S14 measured without the probe, and every open still detected.

> Plain English for an owner who does not read Rust fluently. The change is in the Python
> bench driver.

## What + why
Spike S14 (journal 0107) found blik's ~50 ms start swing was the bench itself:
- the screen probe took `grim` copies back to back through every launch;
- each copy kept sway busy;
- blik's start waits on sway twice inside `set_window`.

A window cannot show pixels before it maps, so the probe has nothing to see until then. The
owner ruled that it waits (D-117).
- **`Probe.hold()`:** pauses the probe and returns once the capture in flight, if any, has
  finished. `run_open` calls it before each launch, so no screen copy overlaps a start.
- **Resume:** `run_open` lets the probe run again as soon as `window_of` has the window (or
  gave up, or the process exited), and detection goes on as before.
- The paused loop now checks every 1 ms instead of 10, so sampling resumes quickly.
- **Recorded:** the probe's description is in the CSV header and, new, in the manifest
  (`probe`), so a compare of an old run against a new one lists the change under "rig
  differences".
- **Unchanged:** next-image and zoom (the probe samples while the viewer is already up) and
  the idle windows (already paused).

## Headless smoke (5 runs per viewer, not a measurement)
Against the 2026-10-09 night's headless rel-A, which had the old probe and an older blik
build (journal 0103), warm medians in ms:

| viewer | window in the tree | image on screen |
|---|---|---|
| blik | 146.8 -> 48.3 | 223.5 -> 152.6 |
| swayimg | 116.6 -> 106.3 | 157.2 -> 146.8 |
| qView | 48.3 -> 31.1 | 118.9 -> 112.4 |

- blik's `set_window` was 10-12 ms in every run, and its start to `App::new` was 36-38 ms
  (111 that night).
- The probe's own latency against blik's stamp is unchanged: 24.2 ms (23.6 that night).
  Waiting for the map does not delay detection.
- Every open was detected; 27 owner canaries were alive afterwards; the smoke's files were
  deleted.

So the load cost every viewer something, and blik the most. Whether the order of viewers
changes is the baseline's to show (T-054).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** sway lists a window only once it has drawn something. **Would break if:** a
  viewer appears in the tree with its picture already up before `window_of` sees it. Then
  the first sample comes up to one window-search poll (~4 ms plus swaymsg's time) late. The
  unchanged probe latency (24 ms) says this did not happen for blik.
- **Assumed:** the DP-1 rig behaves like the headless one. **Check:** H-42, a 6-minute DP-1
  run of `[probecheck]`.
- **Risk:** every older open time in BENCHMARKS.md carries the old probe load. The page says
  so; the 2026-09-01 verdict stands only until the baseline replaces it.

## How to verify
- `python -I bench/bench.py --rig headless --no-net --set g80-jpeg --viewers
  blik,swayimg,qview --runs 5 --tag smoke`: blik's `blik stamps:` log lines show
  `t_wgpu_device - t_wgpu_instance` at ~10-12 ms.
- The run's manifest has `probe` naming D-117.
- `just bench-test`.
