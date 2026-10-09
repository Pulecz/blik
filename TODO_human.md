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
  if the next DP-1 run (after H-41, or T-054's) is the same day; it wants `performance` too:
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
- **H-41** (2026-10-09, unblocks T-057, then T-054) How the bench's screen probe treats a
  launch. Spike S14 (journal 0107) found blik's ~50 ms swing is the probe itself: its `grim`
  screen copies, back to back, keep sway busy while blik's start waits on two round trips.
  blik's `set_window` is 10-12 ms without the probe, 28-73 ms with it (headless); every
  published blik open time carries this. Options:
  - (a) the probe waits until the window maps (`window_of` already sees it), then samples as
    now. A window cannot show pixels before it maps, so nothing is lost but up to one
    window-search poll (~4 ms) at the start. The same rule holds for every viewer. The old
    numbers stop being comparable; BENCHMARKS says so, and the baseline is the first with
    it.
  - (b) slow the probe down (a pause between captures): less load, not none, and a coarser
    time to pixels.
  - (c) keep it and document the penalty: blik keeps losing ~20-100 ms to the bench.

  Recommendation: (a). Then one ~15 min DP-1 run (its own go) of blik, swayimg and qView, to
  check that the swing is gone there too.
  Report back: a, b or c.
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands, including a `blik --no-gpu` riffle + zoom (journal 0089: the Ryzen showed no
  slowdown, so this box is the real test). Question: may blik sessions use ssh to it
  (exarch's key is authorized for exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
