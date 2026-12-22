# S10 - no_gpu: RESULTS

**Verdict: PASS (decisive on this rig).** blik's own UI on Mesa lavapipe takes 0 VRAM and 0 %
idle CPU, and shows the next image in 42 ms (the GPU: 37 ms). It costs about 0.8 s of CPU time
per zoom step and 170 MB more RSS. `--no-gpu` is an adapter choice, not a second renderer.

## Environment
- **Rig:** Ryzen 9 (32 threads), RX 9070 (RADV, 16 GiB) + iGPU; sway, DP-1 3440x1440 at
  175 Hz; kernel 7.2.7; Mesa / vulkan-swrast 26.2.4 (llvmpipe, LLVM 23.1.1).
- **Software:** blik 0.6.20 release build; egui-wgpu 0.36.1. Set g80-jpeg (16 MP camera JPEG).
- **Date:** 2026-10-08. The 1-minute load was about 2 during the runs: the owner's programs and
  the media library organizer's services. That is under 0.1 of the 32 threads; it was run
  with `--force` and noted.
- **Runs:** 5 warm runs per mode, idle / occluded / zoom on runs 1-3, 10 zoom steps each.
- **CSV:** bench/results/2026-10-08-desktop-no-gpu.csv.

## Measurements
Medians over warm runs. "Device delta" is the RX 9070's sysfs VRAM in use, minus just before
the launch; the largest value is shown.

| metric | blik (Vulkan, GPU) | blik-gl (GL, GPU) | blik-lvp (Vulkan, CPU) | budget (lvp) | verdict |
|---|---|---|---|---|---|
| VRAM, process (fdinfo) | 298 MB | 179 MB | **0** | 0 | ok |
| VRAM, device delta | +298 MB | +179 MB | +19 MB | (the "or" of RUN.md) | see below |
| idle CPU | 0.0 % | 0.0 % | 0.0 % | <= 1 % | ok |
| occluded CPU | 0.0 % | 0.0 % | 0.0 % | <= 1 % | ok |
| next image, key to screen | 36.8 ms | 34.2 ms | 42.2 ms (max 61) | <= 2x GPU and < 250 ms | ok (1.15x) |
| zoom step, key to screen | 11.6 ms | 11.6 ms | 21.5 ms (max 27) | < 100 ms | ok |
| CPU time per zoom step (incl. the 0.4 s settle) | 12 ms | 14 ms | 812 ms | - | cost |
| open, launch to picture | 266 ms | 185 ms | 283 ms | - | - |
| t_app_new (main() to App::new) | 128 ms | 42 ms | 86 ms | - | - |
| RSS idle | 211 MB | 210 MB | 375 MB | - | cost |

**The +19 MB device delta under lavapipe** is the size of one 3440 x 1416 RGBA window buffer:
3440 x 1416 x 4 = 19.5 MB. blik's own fdinfo is 0, so this is most likely sway's texture of
the window, which any window on this screen costs. This is UNVERIFIED: sway's fdinfo is not
readable to the user. The RUN.md criterion was "fdinfo shows no VRAM for the process, or the
device delta stays under 16 MiB", and its first half holds.

## Decision
- `--no-gpu` = wgpu restricted to its CPU adapter (lavapipe), built in T-019 (D-106).
- The softbuffer path (B) loses. S1 had 86-105 ms per zoom step at 1080p, against 21.5 ms here
  at 3440x1440, and it would need a second front-end.
- **The cost to state in the docs:** zooming and other full redraws use the CPU, about 0.8 s
  of CPU time per zoom step on 32 threads. On a 4-core laptop that is wall time the owner will
  feel; the R-7 slow-box check (H-4) measures it. Idle stays at 0 %, so nothing burns CPU
  while you look at a picture.

## Gotchas found
- **`VK_DRIVER_FILES` alone does not force the CPU.** The first run, kept as
  `2026-10-08-desktop-no-gpu-run1-gl-fallback.csv`, still took 179-230 MB of VRAM. The cause is
  in egui-wgpu 0.36.1:
  - It enables Vulkan + GL (`setup.rs:242`) and asks for a HighPerformance adapter with
    `force_fallback_adapter: false` (`lib.rs:155`).
  - With only the CPU Vulkan device visible, wgpu chose GL on the RX 9070.
  - T-019 must select the adapter by its type (`native_adapter_selector`, device type Cpu),
    or set `WGPU_BACKEND=vulkan` itself. An environment variable the user forgets is not a
    flag.
- **fdinfo VRAM can be absurd on kernel 7.2.** It reported 968,228,664 KiB (923 GiB) for one
  Xwayland client. bench.py now flags values above the card's size and records the sysfs delta
  next to them.
- **Side finding: wgpu's GL backend on the same GPU** takes 40 % less VRAM (179 vs 298 MB) and
  starts 86 ms sooner (t_app_new 42 vs 128 ms; open 185 vs 266 ms), with the same next-image
  and zoom times.
  - This bears on D2 (the window maps late; the target is under 100 ms) and R-9 (VRAM).
  - sway reported its window as 3440x1385 against 3440x1416 under Vulkan (UNVERIFIED why; the
    screenshots look alike).
  - It is a TASKS row (T-048), not part of this verdict.

## Follow-ups folded elsewhere
- D-106 records the verdict and T-019's shape.
- T-048 is born: the GL backend as default? (startup and VRAM, D2 / R-9).
- bench/README documents the VRAM, zoom, `--viewers-file` and `--tag` additions (f286bb3).
