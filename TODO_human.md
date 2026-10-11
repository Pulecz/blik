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
- **H-54** (2026-10-11, closes T-065; then tag v0.6.30) Install 0.6.30 and try the collage and
  the slideshow's progress line. 0.6.30 adds the collage (`w`: six photos a page in four
  layouts, a frame you move with the arrows that a media library organizer's keys act on), the slideshow's pages and
  rolling cells, shuffle, `[` / `]`, `p` that pauses and resumes where it stood, an optional
  fade, and a media library organizer's progress line along the bottom edge (journal 0129). The script checks the
  version, runs the collage test against the installed blik in the bench kit's private headless
  sway (never your screen, about 40 s), then opens a copy of `~/tmp/blik_test/PHOTOS` with
  scratch config folders in `~/tmp/blik_test/h54` and lists each key with what it should do:
  w, v three times, the arrows, space / backspace, + / -, Enter twice, s (a page every 4 s, the
  line fills over 4 s), p twice (the line stops, then goes on from there), ] and [, r (one
  photo at a time), w, q; you answer y / n. Then a media library organizer: press play on the images page, the line
  fills over each picture's 5 s, and 1-5 / Tab / j / n still land in a media library organizer; y / n.
  Everything goes to `h54.log`.
  ```
  cd ~/playground/claude/image_viewer_organizator/dist && makepkg -sircf && cd .. && sh h54.sh
  ```
  Report back: "done" (the LLM reads h54.log), plus anything that looked wrong.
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
