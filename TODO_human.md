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
  answered (your H-50, parked 2026-10-12) and T-076 is built:** day 1 ran on 2026-10-11 (journal 0114); the kit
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


## Decide
- **H-58** (2026-10-12, unblocks T-062: menus, toolbar, the first-run choice) Three answers,
  then T-062 is built. What it builds (ruled 2026-10-11): `[ui] chrome` = `minimal` (today),
  `menus` (a menu bar), `toolbar` (an icon toolbar; F10 brings the menu bar up and hides it)
  or `full` (both); a one-time overlay over the first picture on a first start with no
  config.toml picks the mode and writes the config. Proposed:
  - **Menus:** File (Recent folders; Open with 1-9; Shrink, Shrink to..., Convert...; Copy
    image, Copy path; Quit). Edit (Undo, Redo; Move to 1-9 and Copy to 1-9 named by their
    target folders, an unset one greyed; Trash, Delete permanently; Mark, Clear marks, Arm cull;
    Rotate / Flip file, Crop). View (Zoom in / out, Fit, Scale; Rotate view; Full screen, Info,
    Filter; Grid, Folder tree, Compare, Collage; Slideshow; Animation; Chrome). Go (Next,
    Previous, First, Last). Help (Keys). Every entry shows its key; a rebind shows too.
  - **Toolbar (17):** Previous, Next | Zoom out, Zoom in, Fit, Full screen | Rotate view
    left, right | Grid, Folder tree, Compare, Collage, Slideshow | Undo, Trash | Info, Keys.

  1. **Icons:**
     - **Phosphor (recommended):** egui-phosphor 0.14, a font of 1531 icons with every one
       the toolbar needs; +489 KB (1.4 % of the binary); MIT; loaded only when a bar shows,
       so `minimal` and the bench pay nothing; a cargo feature `chrome-icons` (on by default).
     - **Bundled SVGs:** the ~20 icons as files drawn by resvg, which blik already has: no
       new crate, +20 KB, but more code of blik's own (a texture per icon and scale).
     - **No icons:** the toolbar shows short words.
  2. **Switching the mode from the menu (View > Chrome):**
     - **For the session (recommended):** the status line names the config key that keeps it;
       blik never rewrites config.toml after the first run.
     - **Saved:** the switch writes `[ui] chrome` into config.toml (blik would then edit your
       config file).
  3. **Done when** (agree, or say what to change):
     1. `[ui] chrome` takes the four modes; no key = `minimal`; an unknown value warns and runs
        `minimal`;
     2. a headless self-test starts each mode and prints its bars: `menus` / `full` show the 5
        menus, `toolbar` / `full` the 17 buttons, `minimal` neither; in `toolbar` F10 shows the
        menu bar, F10 or Esc hides it;
     3. every entry comes from the one command list and shows its live key; a click runs the
        same command as the key (checked by a synthetic click in the headless rig);
     4. Move to / Copy to name their target folders, an unset one greyed;
     5. the first start with no config.toml shows the overlay over the first picture (1-4 or a
        click; Esc or closing = `minimal`) and writes the full config template with the answer,
        never replacing a file, never again; a failed write is a status-line message and the
        overlay comes back next start; command-line tools, self-tests and the bench never show
        it or write;
     6. the switch works as answered in 2;
     7. 10 headless `minimal` starts are no slower than 0.6.31;
     8. icons as answered in 1;
     9. unit tests of the menu generation (no duplicates, every toolbar entry has an icon and a
        key) and of the config key; the usual test suites, clippy and formatting pass;
     10. the bench keeps running `minimal` and its result files say so.

  Report back: e.g. "1 Phosphor, 2 session, 3 agree" (or what to change).
- **H-4** (2026-10-06, unblocks R-7, the slow-machine check; pre-1.0 work since D-127) The
  Toshiba Portege Z20 (Core m5-6Y57, exarch's S1 box, powered on only on demand). Ruled
  2026-10-11: blik sessions reach it through exarch, which prepares the box from blik's
  handoff (`../exarch/image_viewer_organizator_handoff.md`). The LLM then runs the install +
  `blik --selftest` + timed-open checks, including a `blik --no-gpu` riffle + zoom (journal
  0089: the Ryzen showed no slowdown, so this box is the real test).
  Report back: "up now" once the box is on and exarch has applied the handoff.
