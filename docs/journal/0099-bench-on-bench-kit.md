# 0099 - The bench on bench_kit: a headless rig and no network (T-054)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-113, D-115 (new), bench_kit:D-006, bench_kit:D-007
- **Done when:** `bench.py --rig headless` measures every viewer in bench_kit's private sway (open, next,
  idle, VRAM) with nothing on the owner's display; `--no-net` for every contender; a headless calibrate of
  all 12 viewers checked by eye

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner asked for unda's rig and blik's bench to become one kit, `../bench_kit` (v0.1.1; its own
journal 0001), and for a check that a benchmark in it can stand in for runs on the real display
("verify that headless benchmark is usable compared to DP-1 ones"). Two options in bench.py use it:
- **`--rig headless`:**
  - The kit starts a private sway that draws into no screen, on the same graphics card (gles2 on
    the card that drives DP-1).
  - Its output is the owner's mode, 3440x1440 at 175 Hz, minus the 24 px the owner's bar takes,
    so every window is 3440x1416 as on DP-1. It has its own Xwayland for the X11 viewers.
  - bench.py's sway, grim and probe calls all follow two environment variables (SWAYSOCK,
    WAYLAND_DISPLAY), so the driver points them at the rig, and every viewer starts there.
  - Keys come from the kit's virtual keyboard, never from /dev/uinput, which would type into the
    owner's real session.
  - Nothing appears on DP-1, and the owner's keyboard and mouse stay theirs.
- **`--no-net`:** every viewer runs in its own network namespace with only loopback, and with
  every capability dropped (the kit's `NO_NET`, from unda). XnViewMP 1.11.5 checked for updates
  despite its seeded `updater=0` and put an "Update" dialog over the image, which hid the next
  image from the probe.

## Why the keys needed a new keyboard
blik's bench had measured that swayimg and oculante ignore every key from `wtype`. wtype makes a new
virtual keyboard for each call, with a keymap that holds only the keys it types; those two programs
read the keymap once and then misread every key. The kit's keyboard is made once, before any viewer
starts, with the keymap a real keyboard has. In the headless calibrate swayimg and oculante moved to
their second image (43 ms and 101 ms).

## Measured (2026-10-08, headless calibrate, one run each, not published numbers)
- **All 12 viewers opened**, each window 3440x1416.
- **Ten took the next key:** blik 27 ms, swayimg 43, oculante 101, nomacs 42, feh 171, imv 66,
  loupe 37, qView 33, geeqie 164, nsxiv 113. The X11 viewers (feh, nsxiv, pqiv) use the rig's
  Xwayland.
- **xnviewmp:** the update dialog, then fixed by `--no-net`: next 95 ms, title "P1260112.JPG -
  XnView MP".
- **pqiv:** open 337 ms, but `space` never reached the next image in the rig. On DP-1 with
  uinput it did (39 ms, 2026-09-01). Not solved: a headless n/a until it is.
- **feh with `--no-net`:** no window when it ran right after pqiv in one batch. Started alone,
  twice in a row, it opened. X11 does reach both Xwaylands from inside the namespace (`xdpyinfo`
  on :0 and :1). The order effect is UNVERIFIED.
- **The probe on the headless output:** 985 samples in 5 s, a period of 5.0 ms median and 6.9 max
  (DP-1: 6.9 / 11.5), 0 false positives.
- After each batch: owner canaries all alive (26), the rig down with 0 processes left.

## The overnight run (`bench/matrix.toml` run `overnight`, H-34)
One command before bed: `python -I bench/chunks.py --run overnight --keep-going --max-wait-min 30`.
It runs, in order (estimated 255 min):
1. **The repeat check (reliability):** the same 3-viewer chunk on DP-1 three times (rel-A,
   rel-B right after, rel-C after a 10 minute pause), then compares A vs B and A vs C. A FAIL
   marks every later chunk: the numbers are kept but not trusted until the noise is found (owner:
   continue, mark).
2. **The 0.6.24 baseline on DP-1:** g80-jpeg warm N=20 with next; g80-jpeg file-cold + idle +
   occluded + panel-idle; pics2; jpeg-sizes; six formats pairs; the 10,000-file gallery.
3. **Headless parity:** rel-A, g80 warm and the gallery again in the kit's headless rig, then each
   is compared with its DP-1 twin.

`bench/chunks.py` is now a thin wrapper around bench_kit's runner. The runner:
- keeps going past a failed chunk and records it;
- waits up to 30 minutes for load and CPU hogs (a night has cron jobs);
- refuses a chunk while swayidle or a screen locker runs, or DP-1 is off;
- writes every result and compare into `bench/results/overnight.verdict.md`.

Every chunk runs `--no-net`. `--zoom` is left out: no viewer in viewers.toml has a zoom key, so it
would measure nothing.

## unda's second handoff (2026-10-08, informational, base unda 808ad27)
unda found its worst miss (4.7 % of a core while paused) because its own probe caused it. The sink
tap kept PipeWire's graph running, so unda's analyzer repainted 43 times a second. Taken:
- **A probe can change what it measures.** blik's grim probe captured the screen every 5-7 ms
  for the WHOLE batch, idle windows included, so every idle CPU number so far was taken while
  grim was capturing. From this commit the probe pauses during the idle, occluded and panel
  windows, and the CSV header says so (`probe`). Whether the pause changes any viewer's idle CPU
  is UNVERIFIED. The baseline tonight is the first with it, and earlier idle numbers are not
  compared against it without that caveat.
- **CPU per thread** (unda's `bench/threads.py`): into bench_kit as a probe (bench_kit T-004).
- **Ask the program why it drew.** egui's `Context::repaint_causes()` names the `file:line` of
  each repaint request. A counter of them in blik's `--verbose` answers "why is an idle window
  drawing" in one run (T-056).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the headless rig shows the same costs as DP-1. **Would break if:** a viewer paces
  itself to a real screen's vblank, or the missing scanout changes timing. **Check:** tonight's
  parity chunks compare the same chunk on both rigs (bench_kit O-1). Until then headless numbers
  are not published (D-115).
- **Assumed:** `--no-net` changes nothing but online calls. **Would break if:** a viewer waits
  on the network at start. That run then shows a late window, and its row says so.
- **Assumed:** pqiv's missing key is a rig matter, not a real regression. The DP-1 runs keep
  measuring it with uinput.

## How to verify
- `python -I bench/bench.py --rig headless --no-net --calibrate --force` (no display, the agent's
  own).
- `python -I ../bench_kit/tools/rig.py status --project blik --scratch bench/scratch/rig` while a
  run is going.
