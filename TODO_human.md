# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
with exact commands; the owner deletes an item once it is done. Results go to the journal
or DESIGN, never back into this file; `git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | the exact command or the question | what to report back. A decision
item carries the proposal, each option and the done-when in its own text, never a pointer to
DESIGN or TASKS (CLAUDE.md, 2026-10-11).

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
- **H-56** (2026-10-12, before T-078's done-when; spike S17) Look at your clips' decoded
  frames. H-55 timed the decodes without showing them; this shows them. For each clip in
  `~/tmp/blik_test/VIDEOS` the spike writes one sheet: 9 frames in 3 rows, the first frame top
  left, then 8 moments spread over the clip in order. The clips are only read; the sheets go to
  `~/tmp/blik_test/h56/sheets` and are removed at the end. The script:
  1. builds the spike (about a minute the first time);
  2. writes the sheets and logs, per codec and size class only (never a file name), the colour
     difference to the `ffmpeg` program, how many of the fast preview's 8 frames repeat, and
     the exact preview's time; about 10 s a clip, and it waits for Enter if another session's
     check holds the machine;
  3. opens the sheets in blik (scratch config folders). Right arrow or space: the next sheet;
     left arrow: back; q: quit.

  Then you answer y / n: did every sheet show your clip, natural colours (skin, sky, grass),
  the right way up, 9 different moments in order? Everything goes to `h56.log`.
  ```
  cd ~/playground/claude/image_viewer_organizator && sh h56.sh
  ```
  Report back: "done" (the LLM reads h56.log), plus anything that looked wrong.
- **H-36** (2026-10-09, after the overnight run) Undo the night's settings. Skip the governor line
  if another DP-1 bench night (H-45, T-061's runs, T-054) is close; they want `performance`
  too:
  ```
  sudo cpupower frequency-set -g powersave
  ```
  Start swayidle again as your sway config does (or `swaymsg reload` if it is an `exec_always`),
  and switch polybar's "always on" off.
  Report back: "done".
- **H-45** (2026-10-09, unblocks bench_kit's O-1 verdict) **On hold until T-061 is
  answered (your H-50) and T-076 is built:** day 1 ran on 2026-10-11 (journal 0114); the kit
  ruled day 2 runs after T-061, with each run's screen-capture time recorded on both rigs
  (bench_kit:D-024, D-025, kit 0.2.6). Two
  parity runs, on two different days, about 2 hours each; day 2 is left. The DP-1 chunks
  take the screen; each is followed at once by its headless twin (bench_kit handoff
  2026-10-09; the kit's D-015 wants two days). Same settings as the 2026-10-11 night:
  governor `performance`, swayidle not running. The LLM runs, per day:
  ```
  python -I bench/chunks.py --run parity --keep-going --max-wait-min 30
  ```
  Before the second day it moves the first day's parity files into
  `bench/results/parity-run1/` and adds `--redo`; after each day it sends the kit the twins'
  CSV paths to judge, and runs the kit's `tools/parity.py` on them for a preview (one day is
  a preview, two days the ruling; bench_kit handoff 2026-10-10, kit 0.2.5).
  Report back: "go parity" on each day you can leave the screen for 2 hours.
- **H-50** (2026-10-11, unblocks T-061; journal 0122) When you can lend DP-1 for about 15
  minutes: is the probe's slower capture caused by what else runs on your desktop? The
  LLM runs the same 3-viewer chunk twice (blik, swayimg, qView; about 5 minutes each),
  first with your desktop as it is, then after you close the extra terminals and any
  player, browser or game, and compares the probe's capture times. Same settings as before a DP-1 run: governor
  `performance`, swayidle stopped.
  ```
  python -I bench/chunks.py --run t060-dp1 --only rel-A --results bench/results/t061-as-is --keep-going --max-wait-min 30
  python -I bench/chunks.py --run t060-dp1 --only rel-A --results bench/results/t061-bare --keep-going --max-wait-min 30
  python -I bench/probetime.py bench/results/t061-as-is/*.csv bench/results/t061-bare/*.csv
  ```
  Report back: "go h50" when the screen is free; "closed" once the desktop is bare for the
  second run.
## Parked
Items the owner put off: moved here unchanged, steps and all; nothing waits on one, no
session chases it until the owner moves it back to Run now or Decide.

## Decide
- **H-4** (2026-10-06, unblocks R-7, the slow-machine check; pre-1.0 work since D-127) The
  Toshiba Portege Z20 (Core m5-6Y57, exarch's S1 box, powered on only on demand). Ruled
  2026-10-11: blik sessions reach it through exarch, which prepares the box from blik's
  handoff (`../exarch/image_viewer_organizator_handoff.md`). The LLM then runs the install +
  `blik --selftest` + timed-open checks, including a `blik --no-gpu` riffle + zoom (journal
  0089: the Ryzen showed no slowdown, so this box is the real test).
  Report back: "up now" once the box is on and exarch has applied the handoff.
