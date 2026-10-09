# 0107 - Spike S14: blik's ~50 ms swing is the bench's own screen probe (H-40, T-057)

- **Date:** 2026-10-09
- **Commits:** this commit (`spikes/wgpu_start/`: the program, the runner, RUN.md,
  RESULTS.md, the two CSVs)
- **Tier:** spike (S14, Verdict PASS)
- **Decisions:** none new; the probe change is the owner's (H-41)
- **Done when:** (RUN.md) one call or one condition carries the swing, at least 80 % of the
  slow minus fast difference, and blik's reference swings with it. **Met.**

> Plain English for an owner who does not read Rust fluently.

## What + why
Journals 0104-0106 cornered blik's ~50 ms swing inside one call of the toolkit start,
egui-wgpu's `set_window`. They ruled out CPU placement, GPU suspend, and the GPU's clock and
core sleep. The owner chose a spike first (H-40 (a)): a small program that repeats
`set_window`'s steps one by one, with a timer after each, and runs on the headless rig, so
it needs no display and no go.

## What happened
- The program copies egui-wgpu 0.36.1 with blik's default `[perf] renderer = vulkan` setup.
  Its steps are: surface, adapter enumeration, `request_adapter`, device, capabilities,
  egui's renderer, swapchain configure, one frame.
- The runner launches blik (as the reference) and the program in five variants every round:
  without GL, without Mesa's shader cache, without the device-select layer, and with only
  the RX 9070 XT's driver.
- **The 2-round smoke changed the question.** blik's `set_window` was 10 ms, not the bench's
  30-138. The one thing the bench does that the runner did not is its screen probe:
  - bench.py runs `grim` back to back during every launch, to see the image appear;
  - each `grim` asks sway for a copy of the screen.

  So the runner got a switch that runs that same `grim` loop against the rig's sway in odd
  rounds.
- **60 rounds, probe on in the odd ones:**
  - probe off: blik's `set_window` was 10-12 ms in all 30 runs, and main() to App::new
    69-72 ms;
  - probe on: `set_window` 28-73 ms, App::new 99-139 ms;
  - in the bare program, only two calls moved: `request_adapter` (median 1.3 -> 13.9 ms;
    it asks the compositor whether the surface is supported) and the swapchain `configure`
    (0.6 -> 4.7 ms, up to 21). Both wait for answers from the compositor, which is busy
    copying screens.
  - Mesa's shader cache, the device-select layer and the other drivers changed nothing.
- **20 more rounds with the bench's other compositor client as the load:** its window
  search (`swaymsg -t get_tree` every 4 ms) changed nothing (`set_window` 10-13 ms). Only
  the screen copies cost.

## What it means
- **The swing is a measurement artifact, not blik.** A user's blik start has no `grim`
  running next to it. On the headless rig, blik's `set_window` without the probe is ~11 ms.
  With the probe it is 28-73 ms, and on DP-1 it was 51-138 ms in all 135 runs of journals
  0105 and 0106. The two "modes" were two degrees of contention.
- **Every published blik open time carries this penalty**, the 2026-09-01 verdict (blik 9th
  of 12) included, since the probe has always sampled through the launch.
  - Other viewers wait on the compositor while starting too, so some of them likely pay
    something. How much is not measured.
  - The order of the viewers may change once the probe stops loading the compositor during
    a launch.
- **The fix is the bench's, and the owner rules (H-41).** The probe has nothing to see
  before the window maps, so it can wait for the map, which `window_of` already detects, and
  sample from there. The new numbers will not compare with the old ones; the baseline
  (T-054) is the first to use it.
- **H-40 (b), timers inside egui-wgpu, is not needed.**
- **A separate, real start cost:** every blik launch in the runner spent ~36-47 ms in
  `egui_winit::State::new`; in the bench only run 0 did.
  - egui-winit's clipboard opens an X11 connection (`arboard`) next to its Wayland one.
  - With no X program running, that connection can make sway start Xwayland on demand.
    UNVERIFIED; T-059.

## Concepts explained
- **A round trip** is a Wayland client sending a request and blocking until the compositor
  answers. sway answers on one thread, between other work. A screen copy is work that queues
  in front of the answer.
- **A measurement artifact** is a number caused by the act of measuring, here a probe asking
  the same compositor for screen copies while the program it times is asking it questions.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** what holds on the headless rig holds on DP-1. **Would break if:** DP-1 with a
  quiet probe still swings. The check is the first DP-1 run after H-41 (its own go).
- **Assumed:** a probe that waits for the map loses nothing. **Would break if:** a viewer
  shows pixels before sway reports the window in its tree. sway lists a window once its
  first frame is committed, which is also the first time it can show anything.
- **Assumed:** the Xwayland start explains the `egui_winit` cost. **Would break if:** it
  stays with Xwayland already running. UNVERIFIED (T-059).

## How to verify
- `python -I spikes/wgpu_start/run.py --report
  spikes/wgpu_start/results/2026-10-09-desktop.csv` prints the per-probe-state tables of
  RESULTS.md.
- The same with `results/2026-10-09-desktop-ipc.csv` shows the IPC load without effect.
- spikes/wgpu_start/RUN.md has the commands to rerun it (headless, ~10 min).

## Standard feedback
- Helped: the spike gate (spikes/README): the bare copy of `set_window` with blik as the
  reference in the same rounds found a cause four DP-1 runs had not.
