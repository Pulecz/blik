# S14 - wgpu_start: results

**Verdict: PASS (2026-10-09).** The ~50 ms swing in blik's start is the bench measuring
itself. bench.py's screen probe runs `grim` captures back to back during every launch. Each
capture keeps the compositor busy, and the two calls in `set_window` that wait on the
compositor wait longer:
- `request_adapter`, which asks whether the surface is supported;
- the swapchain `configure`.

Without the probe, blik's `set_window` took 10-12 ms in all 30 runs.

## Environment
- Ryzen 9 9950X3D, RX 9070 XT (RADV GFX1201), Mesa as in the manifests of journal 0106,
  kernel 7.2.9.
- bench_kit 0.1.3 headless rig: sway 3440x1440@175Hz on the display GPU's render node.
  Nothing ran on the owner's display.
- Contenders were pinned to the 96 MB CCD (D-116) with no network.
- blik = `target/release/blik` from bf8e909. The spike uses the same egui-wgpu 0.36.1, wgpu
  30.0.1 and winit 0.30.13 (`Cargo.lock` copied from the repo root).
- Owner canaries: 27-28 alive after every run.

## Run 1: 60 rounds, the grim probe on in odd rounds (`results/2026-10-09-desktop.csv`)
Medians in ms (ranges in brackets). The spike's `request_adapter` and `configure`:

| variant | probe off: adapter | probe off: configure | probe on: adapter | probe on: configure |
|---|---|---|---|---|
| default | 1.3 (1.2-1.7) | 0.6 (0.5-0.7) | 13.9 (8.4-32.3) | 4.7 (0.8-19.0) |
| vulkan-only | 1.1 (1.0-1.4) | 0.6 (0.5-0.7) | 9.5 (4.9-31.7) | 4.7 (4.6-20.2) |
| shader-cache-off | 1.3 (1.2-1.5) | 0.7 (0.6-0.9) | 9.4 (8.4-31.1) | 5.1 (0.6-20.7) |
| no-device-select | 1.0 (0.9-1.2) | 0.6 (0.5-0.7) | 6.5 (1.0-19.5) | 9.4 (4.5-21.7) |
| radv-only | 1.1 (1.0-1.2) | 0.6 (0.5-1.1) | 14.7 (4.5-25.9) | 5.3 (4.3-19.7) |

- **The rest of `set_window` is flat** with the probe on or off: device 1.5-3 ms (one 21 ms
  outlier), egui's `Renderer::new` 0.6-5 ms, present 0.6-1 ms.
  - Before it, the instance and the adapter enumeration move a little with the probe on: a
    few ms at the median (default: instance 24.9 -> 27.1, enumerate 6.4 -> 9.7), with
    single runs up to 30-48 ms.
  - Dropping GL (vulkan-only, radv-only) saves ~8 ms of instance time. That is a constant,
    not the swing.
- **Turning off Mesa's shader cache, the device-select layer or the other ICDs changes
  nothing** about the probe's effect.
- **blik, the reference in the same rounds:**

  | probe | `set_window` | main() to App::new |
  |---|---|---|
  | off | 10-12 ms (30 of 30) | 69-72 ms |
  | on | 28-73 ms (median 30) | 99-139 ms |

## Run 2: 20 rounds, bench.py's window search as the load
Data: `results/2026-10-09-desktop-ipc.csv`.
`swaymsg -r -t get_tree` every 4 ms, as `window_of` polls until the window maps. The result:
- blik's `set_window` was 11-13 ms without this load and 10-11 ms with it;
- the spike's adapter and configure stayed flat (1.1-1.5 / 0.6-1.3 ms).

The IPC polling is harmless. The screen copies are the cost.

## Decision
- The swing in journals 0102-0106 is the probe's contention with blik's Wayland round trips,
  not blik.
- On the headless rig it is +20-60 ms on `set_window`. On DP-1 (journals 0105, 0106) every
  run carried 51-138 ms in that step, while the same build without the probe needs ~11 ms
  headless.
- Other viewers do their own round trips while starting, so the probe can cost them time
  too. How much is not measured; it may be less for viewers whose start does not wait on the
  compositor.
- The bench needs a probe that does not run during a launch. That is for the owner to rule
  (H-41): the published numbers change.
- H-40 (b), stamps inside egui-wgpu, is not needed.

## Gotchas found
- Each blik launch in this runner spent ~36 ms (probe off) to ~47 ms (on) in
  `egui_winit::State::new`. In the bench only run 0 did.
  - egui-winit's clipboard starts both `arboard` (X11, through `$DISPLAY`) and
    `smithay-clipboard`.
  - With no X client running, the X11 connection can make sway start Xwayland on demand.
    This is UNVERIFIED as the cause.
  - On a desktop where no X program runs yet, that would be a real start cost for blik
    users. Filed as T-059.
- `wgpu 30`: `SurfaceTexture::present` is gone; it is `Queue::present(frame)` now.

## Follow-ups folded elsewhere
- journal 0107;
- DESIGN O-13;
- TASKS T-057 and T-059 (new);
- TODO_human H-41 (H-40 removed);
- BENCHMARKS: the caveat on every published blik open time;
- spikes/README S14.
