# 0153 - R-7: blik on a slow laptop (the Toshiba Z20), measured over exarch

- **Date:** 2026-10-13
- **Commits:** this commit (`scripts/r7-drive.py`)
- **Tier:** 2 (a measurement tool and R-7's numbers; the commit hook's line bound)
- **Decisions:** none new; checks the bets of D-106 (`--no-gpu` on lavapipe), D-110 (small
  Vulkan memory blocks), D-162 (the scaled first paint) and O-8 (decode on a slow CPU)
- **Done when:** H-4's text: `blik --selftest`, the timed opens and a `--no-gpu` riffle +
  zoom on the Toshiba, counts and timings only

> Plain English for an owner who does not read Rust fluently.

## What + why
R-7 says every number so far comes from a very fast desktop (Ryzen 9950X3D). H-4 tests the
other end: the Toshiba Portege Z20, a Core m5-6Y57 (2 cores, 4 threads, 1.1 GHz base), Intel
HD 515 graphics, 7.8 GB, its own panel eDP-1 at 1920x1080 and 60 Hz.
- exarch installed blik 0.6.38 there from your repo;
- you started sway on its screen;
- the session drove everything over `exarch run z20` (ssh).

The box has no bench_kit and no screen probe. So the new `scripts/r7-drive.py`:
- drives blik through its IPC socket (open, next, quit);
- types the zoom keys with a copy of bench_kit's virtual keyboard (`vkbd.py`), each key
  after a focus guard (sway's focused window must be blik's);
- reads blik's own `--verbose` timers;
- prints numbers only; a guard holds back any line with a path.

The ten photos of `~/tmp/blik_test/PHOTOS` (15.8 MP JPEGs) went over as a tar stream and
were deleted from the box afterwards.

The Ryzen column ran the same driver on the same photos in bench_kit's headless sway at
3440x1440 (the DP-1 mode). The two windows differ in size, so zoom and memory are not like
for like.

## Results
Headless (`--selftest`, `--selftest-decode`, `--selftest-thumbs`; blik's own timers), box vs
Ryzen:
- **Decode** of a whole JPEG (libjpeg-turbo): median 119 vs 55 ms, max 166 vs 82 ms.
- **Browse** with a 150 ms pause per picture: the first one 179 vs 78 ms, every next one 0
  ms on both. Prefetch is ahead.
- **Scrub**, no pause (one decode per step, the worst case): worst 192 vs 134 ms.
- **Thumbnails** come from the camera preview inside each JPEG: 27 vs 9 ms per thumb (a
  scaled decode would take 76 vs 35 ms).

Windows, default renderer (Vulkan with small memory blocks, D-110), medians of 3 opens:
- **Spawn to first paint:** 228 ms on the box vs 149 ms. The box's 228 ms: toolkit ready at
  74, first frame at 88, the scaled decode 119, upload 2.
- **Spawn to the full-size frame:** 498 vs 276 ms (first the scaled paint, then the full
  decode, D-162).
- **Riffle**, one picture per 0.5 s: next to shown 8.5 vs 5.9 ms. Prefetch hides the decode.
- **Idle:** CPU 0.00 % in every mode on both machines. Memory 231 vs 292 MB (a smaller
  window holds smaller textures).
- **Zoom on the GPU:** the first zoom-in step costs 0.3 s of CPU (the full decode); every
  later step stays under one 10 ms tick.

The four renderers on the HD 515, spawn to first paint:
- default (Vulkan, small blocks): 228 ms;
- `vulkan-performance`: 258 ms;
- `gl`: 199 ms;
- `--no-gpu` (lavapipe): 246 ms.

`--no-gpu` on the box:
- **zoom step:** 0.5 s of CPU in, 0.4 s out; from the key until the CPU is quiet, median 144
  ms, worst 388 ms;
- **riffle:** next to shown median 15 ms, worst 54 ms; decode 166 ms, because lavapipe and
  the decoder share four threads;
- **memory:** 385 MB.
On the Ryzen, in the same mode, a zoom step costs 0.5 s of CPU and is quiet after 64 ms.

## What it means for each bet
- **R-7 / O-8, decode on a slow CPU: holds.** The box decodes 2.2 times slower. An open
  still paints in under a quarter of a second, and the next picture shows within one frame
  at a person's pace. The full-size frame of a 15.8 MP photo takes half a second.
- **D-106, `--no-gpu` is acceptable where it is used: holds.** Journal 0088 feared that 0.8
  s of CPU per zoom step would be felt on a 4-core laptop. At 1920x1080 a step costs 0.5 s
  of CPU spread over the threads. The zoomed frame is done in about 0.15 s (worst 0.39 s):
  visible, but usable. A bigger window costs more per step (not measured on the box).
- **D-110, small Vulkan blocks cost nothing on other cards: holds on the HD 515.** The
  default starts 30 ms sooner than `vulkan-performance` (228 vs 258 ms), with the same
  riffle. GL starts 29 ms sooner still, as on the Ryzen (T-048). D-110 kept Vulkan for its
  VRAM and for GL's wrong window rect; nothing here changes that.
- **D-162, the scaled first paint, helps most here.** The first paint lands at 228 ms
  instead of waiting about 500 ms for the full frame.

## Limits (bench_kit:D-040)
- **On battery, nearly empty** (the owner, after the run: the charger was not plugged in).
  The box's log of that boot ends at 19:00:23 with no shutdown sequence: it powered off hard
  right after the session's cleanup call, and came back on mains at 19:07 with both
  batteries at 4-5 %.
  - Its kernel log has no thermal or throttling event.
  - No power daemon switches the CPU policy on this box (no tlp or power-profiles-daemon;
    intel_pstate `powersave`, EPP `balance_performance` on mains too).
  - The firmware's own limits at low charge are unknown. Read the numbers as an upper bound:
    on mains they can only be the same or faster.
  - `upower` is installed but was not running under the bare sway session, so nothing acted
    at critical charge. exarch is asked about a guard (handoff 2026-10-13).
  - `scripts/r7-drive.py` now refuses to run on battery unless given `--on-battery`.
- **No screen probe** ran on the box. Every number is blik's own timer, or the driver's
  clock on blik's output lines. The panel lights up later, probably one 60 Hz frame (16.7
  ms).
- **Small samples:** 3 opens, 9 riffle steps and 5 zoom steps each way, in one run.
- **Different windows:** the Ryzen column ran headless at 3440x1440, the box on its own
  1920x1080 panel.
- **The zoom figure is a proxy.** "Until the CPU is quiet" stands for "the zoomed frame is
  drawn". /proc counts in 10 ms ticks, so a step under one tick reads 0.
- **Not measured:**
  - a batch command (`blik shrink` / `convert`; journal 0050 asked for one, D-069);
  - the grid scrolling;
  - a JPEG above 16 MP.

## Key files walked
- `scripts/r7-drive.py` - the driver:
  - `Blik`: the process and its output lines with arrival times;
  - `ipc()`: one command over the socket;
  - `focused_pid()`: the focus guard;
  - `quiet_after()`: the CPU proxy for a zoom step;
  - `run_mode()`: one renderer;
  - `say()`: the output guard.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik's verbose stamps follow the screen within a frame. **Would break if:**
  sway on the HD 515 holds frames back (not probed). **DESIGN bet:** bench_kit:D-040.
- **Assumed:** your ten photos stand for a typical card. **Would break if:** your real
  folders hold 50 MP and larger files. The Ryzen's 50 MP open is 508 ms on DP-1; on the box
  expect about twice that.
- **Assumed:** the virtual keyboard's keys reach blik like a real keyboard. **Evidence:**
  the zoom steps cost CPU (the first step's full decode, lavapipe's redraws), so the keys
  landed.

## How to verify
- `python -I scripts/r7-drive.py --pics . --self-check`: the guard holds back the planted
  path line.
- `python -I ../bench_kit/tools/busy.py -- python -I scripts/r7-drive.py --kit --pics
  bench/images/public-camera`: every mode reports, in bench_kit's headless sway.
- On a slow box: put `r7-drive.py` and bench_kit's `vkbd.py` side by side, then run
  `WAYLAND_DISPLAY=wayland-1 XDG_RUNTIME_DIR=/run/user/1000 python -I r7-drive.py --pics
  DIR`.

## After the run (exarch's reply, 2026-10-13, exarch d5cbd75)
- **The box is clean after the crash.** No pacman lock, and no failed units. The last pacman
  transaction (blik's install, 17:53) had completed (exarch journal 0023).
- **The battery guard is in place** (exarch:D-046; confirmed by exarch's drain test H-9 at
  20:38, its handoff rewritten 22:42, exarch 61a165e). upower is enabled on the notebooks,
  and powers the box off cleanly at 5 % (low 20 %, critical 10 %). In the test, upowerd
  alone, under a bare sway session, asked logind to power off ("Syncing filesystems"). Open
  risk (unverified): the Z20 drains one battery after the other, and upower acts on the
  combined charge; a flat death above 5 % goes to exarch.
- **`exarch upgrade` refuses** a host on battery (exarch:D-047).
- **Before the next run, read the power state:**
  - `exarch -c ~/exarch-fleet/exarch-config facts z20` prints `power` (mains online /
    offline / none, each battery's percent and health);
  - `exarch run` prints `warning: z20 is on battery (...)` on stderr before the command;
  - `r7-drive.py` stays the stricter check: it refuses on battery.
- **The fleet is the Toshiba only.** A test PC is coming (Ryzen 7 5800X3D, RX 6700 XT). It
  is fast, so it covers "another driver" (AMD on RADV), not "slow". Another axis (a GPU
  without Vulkan, a HiDPI panel on a weak iGPU, slow storage) needs a box the owner enrolls;
  exarch asks for it when blik names the axis.
- **`~/blik-r7` is no longer declared** in the owner's exarch config. The next run asks
  exarch to put the scratch dir back first.
