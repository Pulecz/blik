# 0174 - The fleet's video bench is blik's script: bench/video-bench.py

- **Date:** 2026-10-17
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-190 (new: the method, from the owner's answers)
- **Done when:** the preflight and a headless `--quick` run pass here, the CSV holds every
  metric for both players and both conditions, and the kit's handoff carries the steps, the
  binary and the minutes per box (T-130).

> Plain English. bench_kit runs benchmarks on the owner's other machines, but by its own rule
> it never decides what a project measures. So blik writes the measuring script, and the kit
> copies it, the videos and the blik binary to each box and runs it overnight.

## What + why
The handoff of 2026-10-17 01:55 corrected blik's earlier ask: the kit runs, blik measures
(bench_kit:D-001, D-069). `bench/video-bench.py` plays each of the 24 CC0 clips (journal 0173)
in blik and in mpv, one after the other, five pairs per clip, once fullscreen and once in a
1280x720 window. Each run gives the first frame, CPU, dropped and late frames, the largest
audio-video drift, two seek times and the hardware decoder used. Then blik's grid over the
whole set gives one frame time per video. `--preflight` checks a box before the kit plans a
night. `--judge` prints the owner's verdict per clip and window size: blik against mpv on the
same box (D-190). The owner's answers, asked this session, are D-190.

`bench/mpv_ipc.py` is the client both this script and `scripts/video-test.py` now use, so
the socket code exists once.

## Concepts explained
- **Asking both players the same way.** blik passes a video's properties through to libmpv,
  so `get_property time-pos` means the same in both. Every number is read through that
  socket, the same way on both players, and none of it is a screen time
  (bench_kit:D-040).
- **A seek is done when `seeking` turns false, not when time-pos moves.** A probe on both
  players found that `time-pos` reports the target the moment the seek command arrives,
  while the seek still runs: mpv read 10.0 at 2 ms and finished at 120 ms. The script
  subscribes to `seeking` and times its change back to false.
- **One graphics API for both.** Left alone, mpv picked Vulkan here: it decoded through
  `vulkan` while blik's libmpv, drawing through OpenGL (glow), decoded through `vaapi`. That
  compares two pipelines, not two players. On this box a Vulkan layer (`lsfg-vk`) also hung
  mpv's first start for 30 s. mpv now gets `--gpu-api=opengl`, blik's API, and both decode
  with vaapi.
- **The window size is sway's, set twice if needed.** blik has no size flag. sway sets both
  conditions on the window's process id once it maps. mpv answers `floating enable` by
  asking again for its video's own size (1935 px high on a 4K clip), so the script resizes
  until 1280x720 holds. A run whose window never holds is kept, but marked invalid.
- **Fair starts.** Which player goes first swaps every pair, and each clip is read into the
  page cache before its runs, so neither player pays the cold disk read.

## Key files walked
- `bench/video-bench.py`:
  - `one_run`: one launch and its metrics;
  - `seek_ms`;
  - `grid_run`: stops when the frame count holds for 5 s, because a small screen shows
    fewer cells;
  - `preflight`;
  - `judge`.
- `bench/mpv_ipc.py` - `Ipc` (events kept with their arrival time), `Proc` (stopped by its
  recorded pid only), `wait_for`, `cpu_ticks`.
- `scripts/video-test.py` - imports the shared client. Its CPU check (D-187) gives mpv the
  same `--gpu-api=opengl`: the full run here failed `hevc-2160p60` at mpv 0.2 % of a core
  (34x), the Vulkan hang again. With OpenGL it reads 1.02x, and all 6 load checks PASS.

## Results (headless dry runs on desktop, release 0.6.45; never a measurement, D-190)
- `--preflight`: 6 checks ok here; with `BLIK=/nonexistent` three FAIL rows with their fixes
  and exit 1.
- `--quick` (the 4K and Full HD H.264 clips, one pair, both conditions): 8 runs in 1.9 min,
  0 invalid rows. Every pair PASSES D-190: 0 drops on both; CPU 1.24-1.50x, +0.8 to +1.7
  points. 24 grid frames, median 141 ms, max 391 ms. The window condition reads 1280x720 for
  both players.
- A lead for T-126, UNVERIFIED as a cause: blik is consistently slower on two counts.
  - Seeks take blik 306-470 ms against mpv's 113-266 ms, about +200 ms on every clip.
  - The first frame takes blik 311-527 ms against mpv's 138-164 ms.

  +200 ms is the timeout of libmpv's render wait in `flip_page` (journal 0172, the grid
  frames). The fleet's numbers will say whether it holds on other GPUs.
- Pace: about 14 s a run, so the full set (24 clips x 2 conditions x 5 pairs x 2 players =
  480 runs) takes about 1.9 h a box, plus about 1 min for the grid. yoga3050 is
  slower (estimate x 1.5, UNVERIFIED).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** with `--gpu-api=opengl`, mpv is the fair contender for blik's
  libmpv-on-OpenGL. **Would break if:** a box's OpenGL path is broken while Vulkan works;
  then mpv's runs fail there, and the CSV says so. **DESIGN bet:** D-190.
- **Assumed:** the player's own word over the socket (time-pos > 0, `seeking` false) tracks
  the screen closely enough to compare two players. **Would break if:** one player reports
  a frame before it is shown and the other after; then a screen probe is needed (the owner
  chose the socket for batch 1). **DESIGN bet:** D-190.
- **Assumed:** on a fleet box, the kit's bench sway has no other window and its outputs are
  powered for the run (bench_kit:D-052, D-057). **Would break if:** another client covers
  the player; the preflight only warns about a powered-off output.

## How to verify
```
python -I bench/video-bench.py --preflight --rig headless
python -I ../bench_kit/tools/busy.py -- python -I bench/video-bench.py --rig headless --quick --tag dry
python -I bench/video-bench.py --judge bench/results/<date>-<host>-videos-dry.csv
```

## GUI KB feedback
A lesson that meets the KB's bar (a shipped bug the owner hit, be9c69e, POSTMORTEM
2026-10-17) could not be committed: the KB's `make lock` refuses while its
`standard_handoff.md` waits. It is for lessons/images-and-video.md:
- **Heading:** "A mode that moves on by itself asks what is shown: a slideshow's seconds are
  for pictures".
- **Applies:** general.
- **Seen on:** egui 0.36.1, eframe 0.36.1.
- **Rule:** a timer that advances the cursor (a slideshow, an auto-next) and its progress
  bar are gated on the kind of the current item. A video plays to its end, as mpv's
  `image-display-duration` does. A new media kind gets a check against every mode that moves
  the cursor by itself.
- **Battlefield (blik 0.6.43 to 0.6.44, fixed 0.6.45, `be9c69e`):** a media library organizer started blik with
  `--image-display-duration=5`, and every video moved on after 5 s. The owner: "It has to
  play the full video, not follow the 5s slideshow rule that strictly". The 65-check video
  test never combined a slideshow with a video. The new `slideshow` part fails on 0.6.44.
