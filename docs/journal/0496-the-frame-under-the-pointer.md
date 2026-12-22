# 0496 - the video's frame under the pointer (T-498)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-415 (the last of its four build rows); numbers: B-102 (0490)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
With uosc, a small helper (thumbfast) shows the video's picture at the place the pointer is on. Under
`single_ui = "blik"` no script runs, so blik makes that picture itself: the plate over the time band has the frame, the
time and the chapter's name.

A worker thread holds a second, small mpv core on the same file: paused, silent, decoding on the processor, drawing 192
points wide. It is made at the first place asked for, not when the video opens, so a video whose band is never touched
costs nothing. The time is on the plate at once; the frame comes into it when it is there.

**The newest place wins.** A pointer runs over a hundred places in a second. The worker takes only the newest of those
that wait, so a sweep ends on the last place's frame and never works off a queue. The frame before stays up until
the next one is there, so the plate does not blink.

**The plate has the video's shape at once**, from what mpv says about the track (a phone's portrait clip is turned), so it
does not jump when the frame comes. The plate's drawing is now one function for pictures and videos.

## Key files walked
- `video.rs` `PlaceFrames`: the thread, its two channels; `ThumbCore` is the grid's own frame maker, unchanged.
- `strip_parts.rs` `draw_place_plate`, `draw_fitted`: from the pictures' strip, shared.
- `single_strip.rs` `frame_room`, `aspect_of`.

## Evidence
On a clip of three colours, a chapter each, the plate's middle is red, green and blue at the three places, and red after
a sweep of twenty places that ends there; a frame took 6 ms, the first 18 ms with its core. A public 1080p clip 46 to
97 ms, a 4K HDR file's first 0.3 s (B-102). The part `single` is 23 of 23 in 13 s.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the keyframe before the place is close enough, as thumbfast does. **Would break if:** a file with a
  keyframe every 10 s: the frame can be that early, while the time on the plate is exact.
- A second core reads the file too: on a slow mount both read. Its read-ahead is 128 KiB.
- A frame that does not come in 5 s shows "no frame"; the next place starts a fresh core.

## How to verify
`PARTS=single python -I scripts/video-test.py`; by hand: the pointer along the time band.
