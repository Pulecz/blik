# 0226 - One window frame per video frame: blik drew each twice (T-126, B-53)

- **Date:** 2026-11-06
- **Commits:** (this commit)
- **Tier:** 2 (a fix with a measurement)
- **Decisions:** D-179 (videos on glow), D-187 (the CPU bar against mpv: 1.5x or 2 points)
- **Done when (TASKS T-126):** bench_kit's numbers show blik within 1.5x of mpv's CPU on its
  4K clips, AV1 included, with 0 dropped frames, and `just video-test` passes. This entry is
  the session's part; the row closes on bench_kit's run (B-54).

> Plain English for an owner who does not read Rust fluently.

## What + why
blik costs more CPU than mpv on the same video (B-29: up to 2.6x on z20, where blik also
drops frames on Full HD H.264). T-126 asks where that goes. A profile of blik and mpv
playing a 4K AV1 and a Full HD H.264 clip headless (`perf record`, user space, all threads)
put blik's extra in its window thread: the toolkit's frame (egui's layout, the OpenGL calls,
the GPU driver), where mpv's own drawing thread does less. The `--verbose` line that names
what asked for each frame (T-056) then gained two counts, the frames and egui passes drawn
each second, and they showed the cause: 120 frames a second on a 60 fps clip and 50 on a 25
fps one, two per video frame, one pass each.

The reason is in egui (0.36.2, `context.rs`): a repaint asked with no delay
(`request_repaint()`) is answered with the frame and then a second "settle" frame, "to give
some things time to settle". libmpv calls blik's update function once per new video frame,
and that function asked exactly that, so every video frame was drawn twice. It now asks
`request_repaint_after(1 ms)`: egui treats any delay under its frame time as "now", and
asks for one frame. The GUI KB has this lesson from unda's audio spectrum
(`lessons/egui.md`, "Pace by the data"); blik's video path was written before it.

## Measured (B-53; desktop headless)
- **Frames** (`blik --verbose`, the same launch as video-bench's, fullscreen 3440 x 1440):
  vhd-granvia-snow-h264 (60 fps) 120 -> 60 frames a second, v4k-kalem-boat-av1 (25 fps) 50
  -> 25; passes equal frames in every line, before and after.
- **video-test's `load` part** (`PARTS=load`, the S22 clips, medians of 3 alternating pairs
  against mpv `--vo=gpu`, load1 1.4-1.5 after each): blik's CPU over mpv's 1.81x -> 1.28x
  (hevc-2160p60, 6.3 -> 3.8 %), 1.41x -> 1.33x (av1-2160p60, 4.0 -> 3.0 %), 1.37x -> 0.88x
  (h264-1080p60, 4.0 -> 3.2 %); 0 drops for both. The build before the fix fails hevc-2160p60
  on D-187's bar, the fixed one passes all three.
- **video-bench** (`BLIK=<build> python -I bench/video-bench.py --rig headless --players
  blik,mpv --pairs 1 --conditions fullscreen --no-grid --tag t126-{before,after}`, the 24
  clips of public-videos-1, 7e649ce against the fix, one run each per clip, load1 1.8 / 2.0
  at the starts): blik's CPU median 3.7 % before and after, its window thread 1.75 / 1.7 %;
  the ratio to mpv's median 1.49 -> 1.30 (0.80-1.87 after), D-187's bar failed on 3 clips
  before and on none after, 0 dropped frames anywhere. mpv's own CPU moved between the two
  runs as much as blik's (crewe-train AV1: mpv 2.4 then 4.1 %), so one pair per clip cannot
  credit the ratio to the fix. CSVs `bench/results/2026-11-06-desktop-videos-t126-{before,
  after}.csv`.

So on this box the second frame was cheap: halving the frames shows on video-test's three
60 fps clips (three pairs each) but not above the run-to-run spread of video-bench's single
pairs. The box where blik's CPU and drops failed (z20, B-29) has slower cores, where a frame
costs more; B-54 asks bench_kit for batch 1 again there, 5 pairs, at this commit.

Not touched, still open in T-126: blik's first frame (median 490 ms against mpv's 126 here)
and its seeks (seek 10 s 384 against 154 ms).

## Concepts explained
- **egui's repaint requests.** egui draws only when asked. `request_repaint()` means "draw
  now, and once more after that"; `request_repaint_after(d)` means "draw once, within d". A
  value that changes from outside (a new video frame, a new audio block) wants exactly one
  frame per change, so it asks the second way.
- **A frame nobody asked for.** The `why:` line counts the reasons each frame was asked
  for; egui's settle frame has no reason of its own, so it never showed there. The new
  `(frames F, passes P)` at the end of the line counts every frame drawn that second.

## Key files walked
- `crates/blik/src/video.rs` - `on_update`, libmpv's update callback: one repaint per call.
- `crates/blik/src/main.rs` - `RepaintTally::flush`: the frames and passes per second.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a video never needs egui's settle frame: every new frame or redraw comes with
  its own libmpv update call, and seeks, pauses and the end still wake the window through the
  event thread (unchanged). **Would break if:** a frame stops showing until the next input;
  `just video-test` (150 checks: keys, OSC, the end, the slideshow, the grid) and its `load`
  part pass.
- **Assumed:** headless CPU on desktop says little about z20's. **Would break if:** B-54 shows
  no change on the fleet; then the window thread's per-frame cost is the next lead.
- **Risk:** other wakes (the IPC server, the event thread) still ask `request_repaint()`, two
  frames each; they come a few times a second at most.

## How to verify
- `blik --verbose CLIP` on a 60 fps clip: the `blik: why:` lines end in `(frames 60, passes
  60)`.
- `PARTS=load just video-test`; the video-bench command above.

## GUI KB feedback
- The lesson "Pace by the data: a waker asks `request_repaint_after(1 ms)`" held for
  libmpv's update callback; a blik battlefield goes under it (committed in the KB).
