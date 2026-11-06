# 0228 - Spike S27 PASS: six videos with sound in one blik window (T-160)

- **Date:** 2026-11-06
- **Commits:** (this commit); the spike's code 7167726, its six-blik baseline fe5300e
- **Tier:** 3 (spike S27)
- **Decisions:** D-225 (the bar), D-210 (the tiles only on S27's PASS), D-219 (the tiles are
  the collage), a media library organizer:D-224 (a media library organizer places blik windows on sway)
- **Done when (TASKS T-160, agreed 2026-11-06, D-225):** spikes/video_tiles with RUN.md and
  RESULTS.md, `Verdict: PASS` or `FAIL` against D-225's bar; the numbers in DESIGN; a media library organizer told
  by handoff.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer wants a list of videos to play side by side in one blik window (a media library organizer T-530; blik T-161,
"the tiles"). Today a media library organizer starts one blik per video and places the windows on sway itself
(floating, no border); the owner's note of 2026-11-06: that plays fine, "the issue is the
organizing of each window in that player". So the question for one window was not "can it
play" in general but "does one window with six players play as well as the six windows that
already work". S27 answers that before any app code (D-210).

The spike is a small program of its own (spikes/video_tiles): one eframe window on OpenGL,
six libmpv players in it, each with its own render context drawing into a picture of its
tile's size, the six pictures shown as a 3 x 2 grid. Each player opens an mpv socket, so the
test script reads every tile's dropped frames, decoder and sound output the way it reads a
blik's or an mpv's.

## Measured (desktop headless, the rig at DP-1's 3440x1440, 3 runs of 30 s)
- Six 1080p CC0 clips with sound (two scenes, each H.264, HEVC 10-bit and AV1, 59.94 fps), all
  six playing their sound.
- One window: 0 dropped and 0 delayed frames in every tile; CPU 12.1 / 13.8 / 14.6 % of a core
  (median 13.8); VRAM 901-921 MB; all six playing 0.71-0.74 s after the start.
- Six blik 0.6.57 windows as a media library organizer places them: 0 dropped, 0 delayed; CPU 17.3 / 18.6 / 21.5 %
  (median 18.6); VRAM 1069-1142 MB; all six playing 1.0-1.1 s after the start.
- So the one window costs 0.74x the CPU and 0.86x the VRAM (bar: at most 1.5x), decodes on
  vaapi in every tile and plays six sounds mixed by PipeWire. PASS on every line of D-225.

Why one window is cheaper: six blik processes each run a whole blik (its window, its egui,
its own OpenGL context and swap chain); the spike has one of each and six players inside.

## A run that did not count
The first judged run looped the 20 s clips inside the 30 s window, and mpv resets its drop
counters when a file loops: "after minus before" came out negative and would have hidden any
drop before the loop. The bar's check passed it anyway (its "max is 0" saw -1 to -37). The
script now plays 60 s copies of each clip (stream copied, no re-encode) and refuses a run in
which any counter goes back; the second run is the verdict. Its CSV is kept beside the good
one, named `-looped-invalid`.

## Concepts explained
- **A render context per player.** libmpv can hand its pictures to a program in two ways: draw
  into the program's OpenGL picture (a render context), or in software into memory. blik uses
  the first for videos (D-179); here each of six players gets its own, all on the window's one
  OpenGL connection, and each draws only when it has a new frame.
- **A drop counter that resets.** mpv counts dropped frames per file it plays; a loop starts
  the file again and the count with it. Any measurement over a loop must sum the pieces or
  avoid the loop.

## Key files walked
- `spikes/video_tiles/src/main.rs` - `Tiles` (six cores and render contexts, the 3 x 2 grid,
  one render per update), `on_update`.
- `spikes/video_tiles/run.py` - `launch` (the spike, or six bliks / mpvs floated into the grid
  by pid as a media library organizer does), `one` (one run's numbers), `bar` (D-225's lines).
- `../a media library organizer/internal/mpv/tile.go` and `mpv.go` (read only) - how a media library organizer places and starts bliks.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** desktop's RX 9070 stands for the owner's boxes. **Would break if:** a slower GPU
  or vaapi-less box (z20, the laptop) drops frames with six tiles; T-161's own test runs on
  the rig, a fleet run would tell.
- **Assumed:** 1080p is a media library organizer's case. **Would break if:** a media library organizer tiles 4K clips; not measured.
- **Assumed:** six bliks placed by a media library organizer are the right baseline (the owner's pick). **Would
  break if:** a media library organizer moves to something else.
- **Risk:** the window thread renders all six; a long render (34-39 ms, the first one, the
  shaders) on one tile delays the others' next frame. No frame was late in 3 x 30 s.

## How to verify
- `python -I ../bench_kit/tools/busy.py -- cargo build --release --offline --manifest-path
  spikes/video_tiles/Cargo.toml`, then `python -I ../bench_kit/tools/busy.py -- python -I
  spikes/video_tiles/run.py --runs 3 --secs 30`: the bar's lines and `Verdict: PASS`.
- Also this session: `just installed-test` on the installed 0.6.57 (chrome 33, dialog 29,
  video 158, all PASS).
