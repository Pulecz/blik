# 0495 - speed, loops, shuffle, tracks and devices on a single video's strip (T-497)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-415 (the third of its four build rows)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The rest of what uosc has for a single video, on blik's strip:

- **1x** left of the audio button is the speed. The wheel over it goes by tenths, a click goes back to 1x.
- **more** got the video tracks, the editions, the audio devices (each its own list; greyed where there is nothing to
  choose), "loop this file", "loop the list" and "shuffle what comes next".

**Two kinds of loop.** One file looped is mpv's own (`loop-file`). The list is blik's, not mpv's, so "loop the list" and
the shuffle are blik's: they say what follows a video's end, for this session. With one of them on, the end always goes
on, `[video] at_end = "stay"` or not, and blik does not quit after the last file. `<` and `>` keep the list's order, as
they do in a shuffled slideshow. A list of one starts the same file again (`Video::again`): blik counts an end once per
load, so the replay has to make the next end count.

**Not built:** the row also said "blik's right-click menu, as on pictures". Pictures have no such menu (found while
drawing round 5); what it holds is the open pick RIGHT-A of H-192. Right click on a video stays mpv's pause until then.

## Key files walked
- `strip_lists.rs`: `Row::opens`, `Row::turns`; `tracks_of` is the one reader of mpv's `track-list` for all three kinds.
- `single_strip.rs`: `Part::Speed`; `loop_list` and `order` (the slideshow's `Order`, reused for the shuffle).
- `main.rs` `video_end`, `video.rs` `again`.

## Evidence
The part `single` 22 of 22 in 12 s (27 s before: its clicks waited 0.65 s each so that no two made a double click, which
a strip's button does not care about). A list of one looped twice at its end with blik still up.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody wants the loop kept across starts; it is a switch of the session. **Would break if:** a wish for a
  setting comes: `[video]` has the place.
- `loop-file` over blik's own socket is blik's (it holds the slideshow, for a media library organizer), not the core's; `options/loop-file` is
  the core's. The check had to learn that.
- The audio devices are asked for only when their list opens: mpv then asks every sound system it knows.

## How to verify
`PARTS=single python -I scripts/video-test.py`; by hand: the wheel over `1x`, and more's list.
