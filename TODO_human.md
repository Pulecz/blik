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
  if H-43 or T-054's DP-1 run is the same day; they want `performance` too:
  ```
  sudo cpupower frequency-set -g powersave
  ```
  Start swayidle again as your sway config does (or `swaymsg reload` if it is an `exec_always`),
  and switch polybar's "always on" off.
  Report back: "done".
- **H-43** (2026-10-09, unblocks T-057's end, then T-054) The go for the reliability run on
  DP-1, about 40 minutes, hands off the screen: blik, swayimg and qView, three chunks plus
  one unpinned blik chunk and two compares (`[reliability]` in bench/matrix.toml). READY:
  the kit's compare fixes landed (bench_kit 0.1.4, T-006: rel-A vs rel-B of the night now
  reads PASS). Before it, if H-36
  already restored them:
  ```
  sudo cpupower frequency-set -g performance
  ```
  and swayidle not running (its pid from `pgrep -a swayidle`, then `kill <pid>`). The LLM
  then runs `python -I bench/chunks.py --run reliability --keep-going --max-wait-min 30` and
  stays idle until it ends. Right after it, on the same go, about 3 more minutes for T-058's
  two DP-1 checks (journal 0113):
  ```
  python -I bench/bench.py --no-net --set pics2 --calibrate
  python -I bench/bench.py --no-net --set jpeg-sizes --first d-50mp.jpg --second e-60mp.jpg --viewers xnviewmp --runs 2 --next
  ```
  Report back: "go" when you can leave the screen.
- **H-45** (2026-10-09, unblocks bench_kit's O-1 verdict; after H-43) Two parity runs, on two
  different days, about 2 hours each. The DP-1 chunks take the screen; each is followed at once
  by its headless twin (bench_kit handoff 2026-10-09; the kit's D-015 wants two days). Same
  settings as H-43: governor `performance`, swayidle not running. The LLM runs, per day:
  ```
  python -I bench/chunks.py --run parity --keep-going --max-wait-min 30
  ```
  Before the second day it moves the first day's parity files into `bench/results/parity-run1/`
  and adds `--redo`; after each day it sends the kit the twins' CSV paths to judge, and runs the
  kit's `tools/parity.py` on them for a preview (one day is a preview, two days the ruling;
  bench_kit handoff 2026-10-10, kit 0.2.5).
  Report back: "go parity" on each day you can leave the screen for 2 hours.

## Parked
Items the owner put off: moved here unchanged, steps and all; nothing waits on one, no
session chases it until the owner moves it back to Run now or Decide.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands, including a `blik --no-gpu` riffle + zoom (journal 0089: the Ryzen showed no
  slowdown, so this box is the real test). Question: may blik sessions use ssh to it
  (exarch's key is authorized for exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
