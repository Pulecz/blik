# 0175 - A slideshow plays the video it reaches, walks a strip; uosc; shake risk

- **Date:** 2026-10-17
- **Commits:** (this) and the ones after it, listed at the end
- **Tier:** 2
- **Decisions:** none yet (added as the steps land)
- **Done when:** a media library organizer's three items each have a regression check that fails on 0.6.45 and
  passes on the build (a media library organizer's handoff 2026-10-17); T-129 and T-100 per their rows.

> Plain English. a media library organizer opens blik with a slideshow interval and a mixed list of pictures and
> videos. The owner found three slideshow problems in a media library organizer's H-56 with 0.6.45. This entry
> fixes them and adds two small tasks.

## What + why
### 1 + 2: a video the slideshow reaches draws at once and plays
- **What the owner saw:** the blue "starting the video" stayed until a mouse move or a key,
  and the video then sat paused.
- **Item 1, cause (reproduced):** blik draws a frame in two halves.
  - First half: `video_frame` loads the video on screen, if any.
  - Second half: the slideshow's tick moves the cursor.
  When the tick moves onto a video, this frame's first half has already run, so the video
  loads in the next frame. The tick asked for that next frame only after a whole interval.
  - Before 0.6.45 the progress bar's 33 ms repaints covered the gap. 0.6.45 hid the bar on
    videos (be9c69e), so this regression is ours (likely; 0.6.44 was not re-run).
  - The new check measured the load 3.95 s after the picture on 0.6.45, with the interval at
    2 s. a media library organizer uses 5 s, so the window sat for 5 s or until the owner moved the mouse.
  - Fix: while "starting the video" shows, blik asks for the next frame at once.
- **Item 2, cause:** not reproduced here. These cases all play on 0.6.45:
  - a single video;
  - a video after one that played to its end (mpv's keep-open pauses at the end; that pause
    does not carry over).
  The owner's mpv profile adds only uosc and thumbfast. The remaining lead is UNVERIFIED:
  the key or click that woke the stuck window went to mpv, and space toggles mpv's pause.
- **Item 2, fix (whatever the cause):** a slideshow has one pause, as mpv has.
  - Each video the slideshow reaches gets libmpv's `pause` set from the slideshow's state:
    it plays unless the slideshow is paused.
  - A pause made on the video (space, a click, IPC `pause`) becomes the slideshow's pause.
  - Not at a video's end: keep-open's own pause there would otherwise stop the slideshow.

## Concepts explained
- **A repaint that nobody asks for never comes.** egui draws only when asked: input, a timer
  (`request_repaint_after`), or a callback (`request_repaint`). Any "show this, then do that"
  across two frames has to ask for the second frame itself.
- **libmpv keeps `pause` across `loadfile`.** A paused core loads the next file paused. mpv
  the program does the same, so blik has to set the property itself on each load.

## Key files walked
- `crates/blik/src/main.rs`:
  - `video_frame` - the load sets `pause` in a slideshow; a pause on the video becomes the
    slideshow's;
  - `video_content` - the "starting the video" plate asks for the next frame.
- `crates/blik/src/video.rs` - `load` says whether it loaded a new file.
- `scripts/video-test.py` - `slideshow_video_part` (`PARTS=slideshow_video`). It sends no
  input and opens no socket until its checks, because every IPC request wakes the window.
  The older `slideshow` part polled, which is why it passed on 0.6.45 with the bug in.
  - On 0.6.45: 2 FAILs (the load at 3.95 s; the paused slideshow's video played).
  - On the build: 5/5 PASS (the load at 1.97 s).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a pause on the video means "pause the slideshow" while a slideshow runs.
  **Would break if:** the owner wants to pause one video and have the slideshow go on after
  it; then the sync goes. **DESIGN bet:** none (a media library organizer's item 2, the owner's words).
- **Assumed:** the owner's paused video came from the window's state, not from a media library organizer.
  **Would break if:** the owner sees a paused video again on 0.6.46; then the cause lives in
  a media library organizer's IPC or the mpv profile, and the next check runs with `--mpv-profile=a media library organizer`.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- just bench-build
PARTS=slideshow_video python -I scripts/video-test.py
BLIK=/usr/bin/blik PARTS=slideshow_video python -I scripts/video-test.py   # 0.6.45: 2 FAIL
```
