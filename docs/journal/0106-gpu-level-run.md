# 0106 - The GPU level run: the GPU's power state does not hold blik's ~50 ms either (H-39, T-057)

- **Date:** 2026-10-09
- **Commits:** 897805f (the manifest records each GPU's level and clock; the `[gpu]` run);
  this commit (the run's data)
- **Tier:** 2 (docs + data)
- **Decisions:** none new
- **Done when:** (H-39 (a)) one chunk at each DPM level of the RX 9070 XT, the same hour,
  says whether the GPU's power state holds the swing in `set_window`. **Met: it does
  not.**

> Plain English for an owner who does not read Rust fluently.

## What ran
On DP-1, 07:57-08:17 on 2026-10-09, with the owner at the screen for the sudo steps:
- three chunks of the `[gpu]` run, each with rel-A's arguments, 30 warm runs, and `--cpus
  big`;
- the owner set card1's `power_dpm_force_performance_level` before each chunk:
  - `high`: the memory clock goes to its top level, 1258 MHz. The GFX core still drops to
    its sleep state at idle (sampled `S: 7-63 MHz`).
  - `profile_peak`: the core is held at ~2530 MHz, with no sleep state. Read back before the
    chunk: `gpu_busy_percent` showed 100 % with nothing running, probably an effect of this
    level.
  - `auto`: the normal setting, the control from the same hour.

Each manifest's start and end `gpu` entry confirms the level the chunk ran at. 27 owner
canaries were alive after each chunk.

## Result (warm runs; a run is slow when `set_window` takes 75 ms or more)

| level | slow runs | `set_window` fast | `set_window` slow | rest of the start |
|---|---|---|---|---|
| high | 20 of 30 | 38-72 ms | 89-129 ms | 30-45 ms |
| profile_peak | 16 of 30 | 49-65 ms | 98-133 ms | 31-43 ms |
| auto | 18 of 30 | 53-65 ms | 92-126 ms | 34-44 ms |

- **The GPU's power state is not the cause.** With the core held awake at its peak clock,
  16 of 30 runs were still slow, by the same ~50 ms, in the same stretches. Neither the
  memory clock nor the core waking up explains it.
- **The controls did not move:**
  - swayimg 157.4 / 160.6 / 160.3 ms;
  - qView 115.0 / 116.5 / 116.2 ms.
- **blik's open median follows its mix of slow runs:** 263.4 / 254.4 / 254.2 ms.
- **The compares** (gpu-high vs auto: 8 flags; gpu-peak vs auto: 4) flag blik's start rows,
  which move with the mix. The verdict file has them.
- Across the day's 135 warm DP-1 runs (journal 0105 and this one), 76 were slow (56 %).

## What is ruled out, and what is left
Ruled out so far:
- CPU placement (journal 0105);
- GPU runtime suspend (journal 0105);
- the GPU's clock level and core sleep (this run);
- the compositor's first configure and the Vulkan loader (flat in every run, journal 0105).

Left: something inside `set_window` that sometimes waits ~50 ms. `set_window` does five
things:
1. creates the Wayland surface for Vulkan;
2. picks the adapter;
3. creates the device;
4. builds egui's renderer, whose render pipelines go through Mesa's shader cache;
5. configures the swapchain.

Steps 1, 2, 3 and 5 belong to wgpu, Mesa and the compositor; step 4 belongs to egui.
Splitting them is the next question (H-40).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `profile_peak` keeps the core awake through the whole chunk. **Would break
  if:** the core still entered a sleep state during blik's start. Against it: the core read
  ~2530 MHz at the start and end of the chunk, and in 8 samples before it.
- **Assumed:** the 75 ms line separates the two modes. Nothing fell between 72 and 89 ms in
  these 90 runs.

## How to verify
- `python -I bench/chunks.py --status gpu`: 3 chunks done, 2 compares.
- `bench/results/2026-10-09-desktop-gpu-gpu-{high,peak,auto}.manifest.json`:
  `start.gpu.card1` and `end.gpu.card1` hold the level and the clock.
- The per-run steps come from the `blik_t_*` rows of the three CSVs (the differences between
  neighbouring stamps).
