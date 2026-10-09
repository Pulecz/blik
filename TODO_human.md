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
- **H-35** (2026-10-08, unblocks the overnight run) The 20 minute window, on your go: close the
  browser and any mpv (and your unda player: preflight saw `unda` at 100 % of a core), then say
  "go window". The LLM then runs, hands off for you:
  - a DP-1 calibrate of all 12 viewers with `--no-net` on g80-jpeg, jpeg-sizes and formats
    (~9 min; screenshots checked, then deleted): every viewer opens and takes its next key on DP-1
    without network, and none hangs on a 162 MP file;
  - one headless reliability chunk (~10 min, nothing on DP-1).
- **H-34** (2026-10-08, unblocks T-054, the baseline) The overnight run, ~4.5 h on DP-1 then ~35 min
  headless. Before bed, in this order:
  1. Close what you can: browser, other programs, mpv, your music player. The run records whatever
     stays open (window counts per app) and refuses to start a chunk while a process takes over 25 %
     of a core (it waits up to 30 min).
  2. Notifications to do-not-disturb (a popup over a viewer would be read as a picture change).
  3. Stop swayidle for the night, or DP-1 goes dark after 15 min:
     ```
     pgrep -a swayidle
     kill <that pid>
     ```
  4. The governor (already `performance` after your reboot; check it):
     ```
     cat /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor
     sudo cpupower frequency-set -g performance
     ```
  5. From the repo root, the one command:
     ```
     python -I bench/chunks.py --run overnight --keep-going --max-wait-min 30 2>&1 | tee bench/results/overnight.log
     ```
     Leave the keyboard and mouse alone; the screen shows viewers all night.

  In the morning:
  ```
  sudo cpupower frequency-set -g powersave
  python -I bench/chunks.py --status overnight
  ```
  and start swayidle again as your sway config does (or `swaymsg reload` if it is an `exec_always`).
  Report back: "done"; the LLM reads bench/results/overnight.verdict.md and the CSVs.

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
