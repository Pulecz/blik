# 0321 - the clip barrier's frame known by construction (T-266)

- **Date:** 2026-11-13
- **Commits:** (this) the known frame per clip tile, the show's anchoring seek, the ring kept at
  the render
- **Tier:** 2
- **Decisions:** D-312 (amends D-296 and D-311); D-308 (the ring)
- **Done when:** T-266's (journal 0320), on the release's video suite as it runs for a release
  (every part in parallel): `clipback` and `clipzoom` pass where 0.6.93's package failed them.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
0.6.93's package passed `clipback` alone (3 of 3, and 3 of 3 beside four other parts) and failed
it in the release's video suite, where every part runs on four headless rigs at once. A step back
from the ring showed frame 3 in one tile and 4 in the other, under a line that said both tiles
showed kept frame 4. In the same run `clipzoom` failed: its reference picture, taken the moment a
pause's barrier met, held the frame before in three of four tiles. The package was not installed
yet (the owner still had 0.6.92); 0.6.93 is not tagged, and the fix ships as 0.6.94.

**The cause.** blik's barrier (D-296, T-217) took any render of a tile as "this tile drew the frame
`time-pos` names". mpv sets `time-pos` before it hands the frame to the video output: in v0.41.0's
`write_video`, `vo_is_ready_for_frame`, then `video_pts`, then `vo_queue_frame`. A render can come
in between: a redraw of the frame still in the texture (mpv asks for one when its on-screen
messages change, as at a pause). Under load the hand-over takes longer, so that redraw rendered
frame 3 while `time-pos` already said 4. The barrier met on it, and the ring kept frame 3's pixels
as frame 4. A pass later mpv's real frame 4 arrived, so on screen the error lasted one frame, which
is why only a test that compares a kept frame, or a picture taken at the barrier, saw it.
Timestamped lines for each render's kind showed the pattern: in 4 of 11 barriers of one run, a
redraw reached the target frame's number before the new frame did.

**The fix (D-312).** Each clip tile carries the number of the frame in its core's texture, and
only a new video frame (libmpv's next-frame flags: present, not a redraw, not a repeat) changes it.
The number comes from construction, never from `time-pos` alone: an exact seek's new frame is the
seek's target; each new frame after it counts on by one while `time-pos` and the drop counter
agree (D-311's count). A redraw shows the frame already known. The barrier meets on that number
(and on `time-pos`, as before, only where no number is known). The ring keeps a frame at the
render that made its number known, no longer at the barrier. A tile starts with no number: when
a screen is shown with a tile's number unknown, the show sends that tile one exact seek to the
frame it is on, at a start frame 0, a keyframe, so it costs one decoded frame.

**The check.** On the fix: the five clip parts 50 of 50 alone; the whole video suite in
parallel, the release's condition, 404 of 404 twice (clipback: key to screen 48 ms back from the
ring against 86-88 ms forward, 0 count stops).

## Concepts explained
- **Knowing by construction.** A value read from another thread at about the same moment can
  belong to the next event already. Instead of reading it at the moment, blik derives it from
  what it did: after an exact seek to frame 48, the next new picture is frame 48; after that, the
  next new picture is 49. The read value only confirms the count and stops it when they disagree.
- **A redraw against a new frame.** libmpv tells, before a render, whether it will draw a new
  frame of the video or draw the current one again. Only the first can change which frame is on
  screen.

## Key files walked
- `crates/blik/src/video_tiles/clip_transport.rs` - `CoreSync`'s `known`, `expect`, `anchor_sent`;
  the new-frame block in `clip_transport_frame`; the show's anchoring seek in the barrier loop.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an exact seek's first new frame is its target (mpv's precise seek drops the frames
  before it in the decoder and never queues them). **Would break if:** a seek queued an earlier
  frame first: the count would be one off from then on; the bands in `clipback` and `clipsync`
  read every frame shown, so it would FAIL there. **DESIGN bet:** D-312.
- **Assumed:** the race is the vo's hand-over only, so taking numbers from new frames removes it.
  **Would break if:** mpv renders a new frame and moves `time-pos` two frames on before blik's next
  pass while paused: the count's check stops it (not a wrong key, a missing one).
- **Assumed:** two full parallel runs passing means the fix holds under load. The failure was one
  run of one; the mechanism is closed by construction, not by the passes. **Would break if:** a
  second mechanism files a wrong frame: the release's suite is the place it shows.
- **Known limit:** a tile whose count stopped (a drop, HDR's switch to software decoding) keeps no
  frames and meets on `time-pos` until its next seek.

## How to verify
- `VIDEO=all just video-test` (the release's parallel condition): 404 of 404;
  `PARTS=clipback,clipsync,clipzoom just video-test` alone.
