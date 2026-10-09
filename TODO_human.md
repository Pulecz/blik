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
  if you give H-37's DP-1 go the same day (that run wants `performance` again):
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
- **H-37** (2026-10-09, unblocks T-057, then T-054) How the bench places viewers on the CPU.
  The night's repeat check failed on blik alone: on DP-1 its toolkit start takes either ~105 or
  ~160 ms, in stretches of minutes (journal 0102). The headless rig pins every viewer to the
  CCD with the 96 MB L3 (CPUs 0-7, 16-23) and never showed the slow mode; blik's DP-1 path pins
  nothing. Options:
  - (a) pin every viewer to the 96 MB CCD on both rigs: repeatable before / after compares;
    blik's number is its best case on this CPU;
  - (b) pin nothing: what a user sees, but about twice the runs, and blik's line is two modes;
  - (c) both: (a) for every compare and the baseline, plus one unpinned blik chunk per batch
    that records the spread a user sees.

  Recommendation: (c). Then a ~30 min DP-1 run (its own go): rel-A pinned to the 96 MB CCD,
  pinned to the 32 MB CCD, and unpinned, which tests the lead before anything depends on it.
  Report back: a, b or c; and "go" for that run when you can leave the screen.
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands, including a `blik --no-gpu` riffle + zoom (journal 0089: the Ryzen showed no
  slowdown, so this box is the real test). Question: may blik sessions use ssh to it
  (exarch's key is authorized for exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
