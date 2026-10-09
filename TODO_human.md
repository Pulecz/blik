# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back.

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
- **H-36** (2026-10-09, after the overnight run) Undo the night's settings. Skip the governor line
  if the next DP-1 run (H-40, or T-054's) is the same day; it wants `performance` too:
  ```
  sudo cpupower frequency-set -g powersave
  ```
  Start swayidle again as your sway config does (or `swaymsg reload` if it is an `exec_always`),
  and switch polybar's "always on" off.
  Report back: "done".
## Parked
Items the owner put off: moved here unchanged, steps and all; nothing waits on one, no
session chases it until the owner moves it back to Run now or Decide.

## Decide
- **H-40** (2026-10-09, unblocks T-057, then T-054) How to find the ~50 ms inside wgpu's
  `set_window`. Ruled out so far: CPU placement, GPU suspend, the GPU's clock and core sleep
  (journals 0105, 0106). In 135 DP-1 runs today, 56 % were slow, in stretches of minutes.
  `set_window` does five things: the Vulkan surface, the adapter, the device, egui's
  renderer (its pipelines go through Mesa's shader cache), and the swapchain configure.
  Options:
  - (a) a spike, `spikes/wgpu_start/` (its own crate, never promoted): a bare winit window
    + wgpu doing the same five steps with a stamp after each, launched 30 times on the
    headless rig (no display, no go needed; the swing showed there too, journal 0104), once
    more with `MESA_SHADER_CACHE_DISABLE=true`. It says which call waits, and whether egui
    is involved at all. Nothing in blik changes.
  - (b) stamps inside egui-wgpu's `set_window`, in blik itself: a second vendored crate (a
    D-row), removed at O-7 like eframe. It measures blik's real path, on DP-1.
  - (c) stop chasing for now: T-054 runs with the swing as a known two-mode cost, and the
    kit's compare learns to judge blik's fast and slow runs apart. That is a bigger compare
    change than T-006.

  Recommendation: (a). It is the cheapest, it changes nothing in blik, and it can run
  headless.
  Report back: a, b or c.
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands, including a `blik --no-gpu` riffle + zoom (journal 0089: the Ryzen showed no
  slowdown, so this box is the real test). Question: may blik sessions use ssh to it
  (exarch's key is authorized for exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
