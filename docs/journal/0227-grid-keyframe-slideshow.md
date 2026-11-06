# 0227 - A video's grid cell flips through its keyframes (T-139)

- **Date:** 2026-11-06
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-224 (the selected cell; `hover`, `both`, `off` the other values), D-201
  (spike S23: thumbfast's options, 6 keyframes of a 4K HEVC clip in under 0.5 s)
- **Done when (TASKS T-139, agreed 2026-11-06):** video-test: the selected video cell's pixels
  take at least 5 different frames in 5 s and stop changing when the cursor leaves; the first
  change on the 4K HEVC clip within 0.6 s; no repaint and no core while no video cell is
  selected; the owner's test (H-93).

> Plain English for an owner who does not read Rust fluently.

## What + why
In the grid, a video shows one still: the keyframe before 10 % of its length (D-186). One
still says little about a clip. Now the video cell under the keyboard cursor flips through
six keyframes spread over the clip, one every 0.7 s, like a thumbnail scrubbing by itself
(the idea of mpv's thumbfast script and of file managers' video previews; S23 measured it).
The owner ruled the selected cell (D-224); `[grid] video_slideshow = "hover"` follows the
mouse instead, `"both"` does both, `"off"` keeps the one still.

How it works, in four parts:
- **Which cells.** Each grid frame picks the active cells: the cursor's (selected / both)
  and the pointer's (hover / both), each only if it is a video, on screen, and not an mpv
  EDL (an EDL plays its parts from other files). At most two, never one twice.
- **The worker.** An active cell gets a thread of its own (`blik-slideshow`) with its own
  libmpv core in software, set up as S23 measured (skip the loop filter, fast decoding, no
  read-ahead, 2 decoder threads). It opens the clip at 25 % and then seeks to the keyframes
  before 5, 7, 9, 11 and 1 twelfths; each picture goes to the window as it lands, with one
  repaint request. The 25 % start matters: the cell's still is from 10 %, so the first new
  picture is a visible change at once. When the six are in, the thread ends and its core
  with it.
- **The cycle.** The cell shows the first keyframe as it lands and then the next every
  0.7 s, round and round, through those that have landed. Each switch asks for exactly one
  frame at the switch time; between switches blik draws nothing.
- **Stop.** When the cursor leaves the cell (or the grid closes), the cell's slideshow is
  dropped: a stop flag tells the worker to quit before its next keyframe, its pictures are
  freed, and the still shows again. The window never waits for the worker.

## Measured (desktop headless, `PARTS=gridshow just video-test`)
- The 4K HEVC clip (S22's hevc-2160p60, 30 s, a keyframe every 2 s): six keyframes in 0.41 s
  (the first at 89-99 ms after the key); the cell's first visible change 0.13 s after the
  key (bar 0.6 s); 5 different pictures in 5 s (bar 5), the still included. The clip allows
  6: the keyframe before 1/12 (2 s) is the still's own; of the other five, two looked alike
  to the test's measure (bytes off by more than 40; the closest pair it kept was 305 bytes
  apart). Which two, and why, was not checked: the log shows six keyframes at six places.
- While cycling: 2 frames a second (the switches); before the fix below, 13.
- Cursor back on the picture: the worker and its core are gone within 3 s, the cell is still
  for 2 s, and no frame is drawn in those 2 s (no `blik: why:` line).
- `video_slideshow = "off"`: no slideshow starts on the video cell.
- The full `just video-test`: 158 of 158 checks pass.

## The early timer (found by the test)
The first run drew 13 frames a second while the cell was cycling, where 1.4 were expected.
The `blik: why:` line named the switch timer. The reason is in egui (0.36.2, `context.rs`
lines 149-151): `request_repaint_after(d)` subtracts egui's predicted frame time from `d`,
"to make it less likely we over-shoot the target". So the timer woke about 17 ms before the
switch, the frame still showed the old keyframe, asked again for "the rest", which was now
under one frame time and so immediate, and that repeated until the switch passed. The timer
now asks for the time to the switch plus the predicted frame time plus 2 ms, and lands just
after it: one frame per switch.

## Concepts explained
- **A thread that is never joined.** Joining a thread means waiting for it to finish. The
  window drops a cell's worker without waiting: it sets a shared flag (an `AtomicBool`, a
  true/false both threads can read safely) and moves on; the worker sees the flag between
  keyframes and ends by itself. A keyframe can take long on a slow disk, and the window
  must not freeze for it.
- **A channel.** The worker hands each picture over through an `mpsc` channel, a queue with
  one sending end and one receiving end. The window empties it at the start of each grid
  frame, before the cells are painted, so a keyframe shows on the frame its worker woke.
- **libmpv's threads inherit the name.** A thread started by another thread gets its name on
  Linux, so libmpv's and the decoder's threads also read `blik-slideshow`. The test counts
  the `slideshow start` lines for "one worker" and uses the threads only for "all gone".

## Key files walked
- `crates/blik/src/video.rs` - `ThumbCore::with_options` / `keyframe_first` /
  `keyframe_seek` (the grid core's load and wait, split so a seek reuses them),
  `Slideshow` (the worker), `GridShows` (the active cells, their pictures and the switch
  timer), `cycle_index`.
- `crates/blik/src/grid.rs` - `slideshow_cells` (which cells), the grid frame's take / sync
  calls, `draw_cell` preferring the slideshow's picture.
- `crates/blik-core/src/config.rs` - `GridSlideshow` and `[grid] video_slideshow`.
- `scripts/video-test.py` - `gridshow_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** six keyframes at most two seconds apart are cheap enough to gather on every
  cursor stop on a video. **Would break if:** a slow box (z20) or a network folder makes
  riffling through a grid of videos start and drop workers faster than they end; each
  dropped worker still finishes its current keyframe. The owner's test runs on the real box.
- **Assumed:** egui keeps subtracting the predicted frame time from a delayed repaint.
  **Would break if:** a later egui drops it; the switch would then land a frame late (17 ms),
  which nobody sees.
- **Risk:** a clip with keyframes far apart (one every 10 s) gives fewer different pictures;
  the cycle then repeats the same ones. Not a fault, the clip has no more.

## The owner's test (H-93, 2026-11-06, package 0.6.57)
`h93.sh` on the installed package, CC0 clips: the selected cell flips about every 0.7 s, the
first change almost at once, it stops when the cursor leaves, nothing moves with the cursor on
the photo, a video plays as before; the pace "seems fine". Hover: the cell under the mouse
flips and stops (the log's blank answer was a double Enter, the owner: "It worked fine"), and
the keyboard cursor alone leaves the videos still. v0.6.57 tagged.

## How to verify
- `PARTS=gridshow just video-test` (8 checks).
- `blik --verbose --grid DIR` on a folder of videos: `blik: slideshow start N`, six
  `blik: slideshow frame K at P % T ms` lines, `slideshow worker done, 6 keyframes, core
  closed`, then `slideshow stop N` when the cursor leaves.

## GUI KB feedback
- New lesson committed in the KB: egui subtracts the predicted frame time from
  `request_repaint_after`, so a timer that must land after a moment adds it back.
