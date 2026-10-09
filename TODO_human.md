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
  if H-39's GPU check runs the same day; it wants `performance` too:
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
- **H-39** (2026-10-09, unblocks T-057, then T-054) How to split blik's ~50 ms swing next.
  The placement run (journal 0105) put all of it in one step, wgpu's `set_window` (surface,
  adapter, device, swapchain): 51-69 ms fast or 79-138 ms slow, in stretches of minutes,
  pinned or not. Runtime power management is ruled out (both GPUs never suspended).
  Options:
  - (a) the GPU's power state: the bench reads the RX 9070 XT's clock level and busy % from
    sysfs right before each blik start (no Rust, no root). Then one ~15 min DP-1 run with
    the GPU clock held high, with your root step before it:
    ```
    echo high | sudo tee /sys/class/drm/card1/device/power_dpm_force_performance_level
    ```
    and after it:
    ```
    echo auto | sudo tee /sys/class/drm/card1/device/power_dpm_force_performance_level
    ```
    If the slow runs vanish, the swing is the GPU waking up, outside blik.
  - (b) stamps inside egui-wgpu's `set_window` (surface / adapter / device / configure): a
    second vendored crate, removed at O-7 like eframe. It says which call, not why.
  - (c) (a) first, then (b) only if (a) does not explain it.

  Recommendation: (c). The run is its own go.
  Report back: a, b or c.
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands, including a `blik --no-gpu` riffle + zoom (journal 0089: the Ryzen showed no
  slowdown, so this box is the real test). Question: may blik sessions use ssh to it
  (exarch's key is authorized for exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
