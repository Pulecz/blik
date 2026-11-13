# 0315 - video lists as view tiles, measured against plain tiles (T-255); the grid part alone (T-250)

- **Date:** 2026-11-13
- **Commits:** 3b5e84c (T-250), (this) (T-255)
- **Tier:** 2
- **Decisions:** D-304 (T-255 (2), its bars), D-303 (T-250 A), D-260 (view tiles), D-259 (F8 /
  Shift+Enter the grid on a video), D-247 (Esc never quits)
- **Done when:** T-255: the owner rules the way (D-304); under `--keys=mpv` F8 and Shift+Enter on a
  video tile open blik's grid of that tile's list and the same key closes it; a `--version` feature
  word for a media library organizer. T-250: the cause named and fixed, then three 4-rig runs in a row PASS both checks.
- **Status:** T-255's blik part done (`view-tile-videos`, 0.6.91); a media library organizer's launch and the owner's test
  wait on a media library organizer. T-250 done: three 4-rig runs in a row on 0.6.91's package PASS both checks.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The owner, through a media library organizer: F8 and Shift+Enter on a video tile did not open blik's grid (F8 opened
mpv's playlist). A plain tile is a bare mpv core, and mpv has no grid. A view tile is a whole blik
view in its cell, with the grid already (D-260, D-259). The owner ruled that a media library organizer starts video-only
lists as view tiles, measured first against plain tiles (D-304). blik changes no behaviour here: a
view tile has played videos since 0.6.74. The new `view-tile-videos` word in `--version` tells a media library organizer
that this blik was measured for it, so a media library organizer can choose view tiles only on a blik that has it.

The measurement (`PARTS=viewvideo`, by name only) starts a media library organizer's way: a tiles window with a media library organizer's
profile (hwdec=vaapi) and keys, three helpers, each sent one `loadlist ... replace`. The lists are a
portrait HEVC 720x1280, a 1920x1080 60 fps H.264 and a second portrait HEVC. Ten windows of each kind,
alternating. The view tiles passed every bar, and by a wide margin on the start: their first frame
on the screen came 32 ms after the loadlist, the plain tiles' 270 ms.

T-250 (D-303): the `grid` part now runs alone on rig 1 after the parallel phase, as four other
timing parts already do. Its median FAILed only beside another rig's videos (journal 0313).

## Concepts explained
- **Why the view tiles start faster.** In every plain tile, mpv's `VO:` line came 200-206 ms before
  the first frame: mpv waits up to 200 ms for blik to draw, and since 0.6.90 a plain tile does not
  draw before mpv reports the video's shape (journal 0314). A view tile draws through blik's own
  video path (main.rs), which waits only for its cell to be laid out. It made its texture before
  `VO:` in 28 of 30 tiles, and every one was lit. That is a finding for T-256: on 0.6.89 a plain tile
  in the same order went black, so the order alone does not break a core; something in the plain
  tiles' path does.
- **Esc in the grid.** The done-when first said "Esc goes back". Under `--keys=mpv`, Esc in blik's
  grid only leaves fullscreen, in every window (D-247: Esc never quits), and the key that opened
  the grid closes it. The owner kept that ("Keep Esc as is"); the done-when was corrected.

## Key files walked
- `scripts/video-test.py` - `viewvideo_part` (NEW): the two kinds of window, the first frame polled on
  the screen (`suite_waits.grab_until`, 5 ms apart), four shots, drops on each tile's socket, the
  window's CPU; `lit_clip` takes a frame rate; `viewtile`'s `--version` check names the new word.
- `crates/blik/src/main.rs` - `features_line`: `view-tile-videos`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the rig's numbers carry over to the owner's desktop. **Would break if:** the
  owner's a media library organizer play of a video list as view tiles shows a dark or late tile; the owner's test after
  a media library organizer's change watches for it. **DESIGN bet:** D-304.
- **Assumed:** a view tile's whole blik view costs little next to its video. Measured: the window's
  CPU 8.9 % against 8.4 % (1.06x, bar 1.25x). **Would break if:** a long list or a book in a view
  tile; not measured here.
- **Assumed:** D-304's bars were invented, not measured before; the view tiles cleared each one
  with room (lit 1.0 on every shot, 0 drops, 32 against 270 ms, 1.06x).

## Results (2026-11-13, desktop's headless rig, /usr/bin/blik 0.6.90)
- `PARTS=viewvideo` (VIEWVIDEO_RUNS=10), 279 s: view tiles 30 of 30 lit on four shots each, 0 drops
  in 10 s in every tile, first frame median 0.032 s (0.015-0.061), CPU median 8.9 %; plain tiles 30
  of 30 lit, 0 drops, first frame 0.270 s (0.235-0.299), CPU 8.4 %. VO to the first frame: plain
  200-206 ms in every tile, view 5-105 ms. Shift+Enter opened the grid; Esc kept it (D-247) and F8
  then closed it, which FAILed the first wording of the key check; the check now taps the same key
  twice.
- T-250, `RIGS=4 VIDEO=all SUITES=video just installed-test` with `grid` alone: 394/394 PASS, grid
  1 s, 157 s of desktop's 160 s. Runs 2 and 3 refused to start: the rig's load check FAILed on a media library organizer at
  87-97 % and the browsers.
- T-250 on 0.6.91's package (sha256 b42e737fd5babea5...), `RIGS=4 VIDEO=all SUITES=video`, three runs in
  a row from 09:23: 394/394 PASS each, 150 s of 160 each, grid 1 s alone; the grid frame's median and
  the collage cells' lit check PASS in all three.
- The release's other suites on the same binary (installed-test's pick by area: chrome dialog video):
  chrome 33/33 (15 s), dialog 31/31 (31 s). The tag waits on the owner's test of a media library organizer's view-tile
  launch (D-304).
- Open tasks after this entry: 17 (16 open or waiting, T-144 parked).

## How to verify
```
PARTS=viewvideo just video-test
RIGS=4 VIDEO=all SUITES=video just installed-test
blik --version | grep -c view-tile-videos
```
