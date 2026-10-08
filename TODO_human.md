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
- **H-34** (2026-10-08, unblocks T-054, the reliability pass) Reboot (the running kernel is
  7.2.7, the installed one 7.2.8; the chunk runner refuses until they match). After the reboot,
  start a session and say "reliability". Then, when the LLM asks:
  ```
  sudo cpupower frequency-set -g performance
  ```
  The LLM checks it took and runs the three reliability chunks (about 46 minutes on DP-1, hands
  off). At the end, put the governor back:
  ```
  sudo cpupower frequency-set -g powersave
  ```
  Quieter numbers come from fewer open apps (the first manifest saw other programs, 14 of a browser
  windows); close what you can, and the manifest records what stayed open.

## Decide
- **H-4** (2026-10-06, unblocks R-7, a v1.0 gate) Slow-CPU check on the Toshiba Portege
  Z20 (Core m5-6Y57, in the home network - exarch's S1 box, powered on only on demand). Tell the
  LLM when it is up; the LLM then writes the exact install + `blik --selftest` + timed-open
  commands, including a `blik --no-gpu` riffle + zoom (journal 0089: the Ryzen showed no
  slowdown, so this box is the real test). Question: may blik sessions use ssh to it
  (exarch's key is authorized for exarch only), or do you run the commands at the box?
  Report back: "up now" + ssh yes / no.
