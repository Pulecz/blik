# TODO_human - the owner's queue

The LLM's work lives in `TASKS.md`; this file is the owner's. It holds only what the LLM
cannot do: runs against real data or real devices, root and system actions, accounts and
network the LLM must not touch, and decisions waiting on the owner. The LLM adds items
as numbered steps and prints them in chat the moment it adds them; the owner deletes an
item once it is done. Results go to the journal or DESIGN, never back into this file;
`git log` is the history.

Item shape: id `H-n` | date added | what it unblocks (`T-nnn`, `Q-n`, `O-n`, `Sn`) | one
line of what and why | numbered steps, each with its command inline, only what the owner's
hands must do, never a pointer to a spike doc | what to report back, only for what the
LLM cannot read itself (standard rule 4, 2.9.0; older items get the shape when next
touched). A decision item carries the proposal, each option and the done-when in its own
text, never a pointer to DESIGN or TASKS (CLAUDE.md, 2026-10-11).

A package test is a script (D-096): `sh hNN.sh` in the repo root. It says what each step does,
waits for Enter at the GUI steps, and logs everything to `hNN.log`, which the LLM reads itself.
Report back "done", plus anything that looked wrong.

## Run now
- **H-62** (2026-10-12, closes your two H-60 notes, journal 0140; then tag v0.6.34) Try Open
  folder with subfolders and F10's menu bar on top in the 0.6.34 package.
  1. Install it:
     `cd ~/playground/claude/image_viewer_organizator/dist && makepkg -sircf && cd ..`
  2. Run the test from the repo root: `sh h62.sh`. It checks the version, runs the chrome and
     dialog tests against the installed blik headless (about 1 minute, nothing on your screen),
     then opens copies of `~/tmp/blik_test/PHOTOS` in `~/tmp/blik_test/h62` (removed at the end)
     twice with the toolbar:
     - first: F10 puts the menu bar on the very top and the toolbar below it; Esc moves it back;
       ctrl+shift+o, `~`, type `tmp/blik_test/h62/nest`, Enter, Enter: the bottom line says
       5 images (recursive); q quits;
     - second, with `open_folder_recursive = false` in its config: the same pick says 3 images;
       q quits.
     After each run you answer y or n, and one line at the end; everything goes to `h62.log`.
  Report back: "done".
- **H-57** (2026-10-12, rules T-072) Should the cull keys work inside the collage? Today
  the collage refuses them ("1: not in the collage yet - close it first (w)"), so you leave
  the collage to cull. The script works on a copy of `~/tmp/blik_test/PHOTOS` in
  `~/tmp/blik_test/h57` (removed at the end) with scratch config folders and two targets set
  for the run, 1 = keep and 2 = reject. In blik:
  1. w: the collage; arrows move the accent frame between the photos;
  2. on a photo you would cull, 1: the refusal line, nothing moves;
  3. today's way: w (back to the framed photo), 1 or 2 (moves it), w (the collage again);
  4. u: undo the last move (u is not refused inside the collage);
  5. Enter / Enter: the framed photo full size and back (no culling there either);
  6. cull a handful as on a real card, then q.

  The script checks every photo is accounted for, then asks for one word:
  - **yes:** 1-9, Delete and u act on the framed photo and the page refills without it;
    rotate / flip / crop stay refused. A design note and a done-when come to you first.
  - **no:** the collage stays a viewing mode; the line becomes "1: not in the collage - close
    it first (w)"; T-072 is closed.
  - **unsure:** T-072 stays open.

  Plus one line why. Everything goes to `h57.log`.
  ```
  cd ~/playground/claude/image_viewer_organizator && sh h57.sh
  ```
  Report back: "done" (the LLM reads h57.log).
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
  answered (H-50 ruled the desktop out, journal 0139; your H-61, a run after a reboot, is
  next) and T-076 is built:** day 1 ran on 2026-10-11 (journal 0114); the kit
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
## Parked
Items the owner put off: moved here unchanged, steps and all; nothing waits on one, no
session chases it until the owner moves it back to Run now or Decide.

## Decide
- **H-61** (2026-10-12, unblocks T-061; journal 0139) May T-061's next step start with a
  reboot? H-50 ruled your desktop out (capture max 25.0 ms as it was, 24.0 bare). The probe's
  capture time follows how long the machine has been up: 13 ms at 0.3 days (swap untouched),
  18 ms at 2.8 days (6 GB swapped), 25 ms at 3.5 days (swap full). A run right after a boot
  tells uptime apart from the rest. The rule, written before the run: capture max 14 ms or
  less = uptime is the trigger (the bench then checks uptime and swap before a chunk); above
  18 ms = not uptime.
  1. Reboot when it suits you (the session never reboots), log in, start your desktop as
     usual (terminals are fine).
  2. Set the governor and keep swayidle stopped, as before a DP-1 night:
     `sudo cpupower frequency-set -g performance`
  3. Reply "booted": the session runs
     `python -I bench/chunks.py --run t060-dp1 --only rel-A --results bench/results/t061-boot --keep-going --max-wait-min 30`
     on DP-1 (about 5 minutes, hands off the screen), then compares it with H-50's two runs.
  Report back: "booted", or "no reboot" (T-061 then waits for the next natural boot).
- **H-4** (2026-10-06, unblocks R-7, the slow-machine check; pre-1.0 work since D-127) The
  Toshiba Portege Z20 (Core m5-6Y57, exarch's S1 box, powered on only on demand). Ruled
  2026-10-11: blik sessions reach it through exarch, which prepares the box from blik's
  handoff (`../exarch/image_viewer_organizator_handoff.md`). The LLM then runs the install +
  `blik --selftest` + timed-open checks, including a `blik --no-gpu` riffle + zoom (journal
  0089: the Ryzen showed no slowdown, so this box is the real test).
  Report back: "up now" once the box is on and exarch has applied the handoff.
