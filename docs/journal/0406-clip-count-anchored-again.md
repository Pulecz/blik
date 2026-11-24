# 0406 - a clip tile's stopped frame count is anchored again at the next op (T-372)

- **Date:** 2026-11-24
- **Commits:** 785a054, d12187e (the story in clipback's FAIL), 77edccd, 944dfd6, 4a53c82 (the case), the fix
  with this entry
- **Tier:** 2
- **Decisions:** D-364 (amends D-312)
- **Done when:** the cause placed from a failing run's lines, fixed or named, and three full video suites
  green on testpc (T-372's row)

> Plain English for an owner who does not read Rust fluently.

## What + why
0.6.123's video suite on testpc FAILed clipback's ring checks in 3 of 15 full runs: a `,` step back
went through the slow seek although the frame should have been kept in the ring. The story the check
now prints placed it. One tile's line read `blik: clip tile 2 frame count stopped after frame 0
(time-pos Some(0), 0 drops)`. A screen shown starts with an exact seek to frame 0 and then plays. Its
frame 1 was drawn while blik still read `time-pos` as 0. The count rule (D-311) wants `time-pos` to be
the counted frame or the next one, so it stopped that tile's count. A stopped count was anchored
again only when a screen was shown, so that tile kept no frame for the rest of the run.

D-364, the owner's pick: any op (a pause, a step, a seek) now anchors a tile whose frame is unknown.
At the op's frame it gets one exact seek to the frame it is on, and a step it would take is sent as
an exact seek. The frame after an exact seek is known by construction, so the count runs again and
the ring keeps the steps that follow.

## Why `time-pos` can name the frame before
blik reads `time-pos` from libmpv's events, which arrive on blik's calls thread. Whether a frame is
new comes from the render on the window thread. Nothing orders the two, so a busy box can deliver the
event after the render. 0321 knew only the other side of it: mpv sets `time-pos` before it queues a
frame, so it can name the frame after the one drawn.

## The case that shows it (clipback)
No full run fails on demand. At 4x it happens at every wrap of the clip's loop, which is an exact
seek to frame 0 and then play. On testpc tile 2 stopped at 3 of 3 wraps and tile 1 at 1 of 3, on
0.6.123 and the fix alike, with 0 drops. clipback's new case plays a screen at 4x until a count stops
after a wrap, pauses, steps `.` three times and `,` twice. It wants both `,` shown from the ring:
- 0.6.123: FAIL, the first `,` back went through the barrier's seek, not the ring;
- the fix: PASS.

A drop cannot be the trigger on the rig: clipsync's `framedrop=vo` counted 0 drops in every run.

## Concepts explained
- **Anchoring.** A frame number blik knows for sure: after an exact seek to frame 48, the next new
  picture is frame 48. Counting on from there is safe while each new picture comes with the
  `time-pos` and drop count that agree. At the first disagreement blik stops counting rather than
  guess, and anchors again later.

## Key files walked
- `crates/blik/src/video_tiles/clip_transport.rs`: the barrier loop. The anchoring seek no longer
  needs `b.name == "show"`, and a move for an unknown tile is a seek.
- `scripts/video-test.py` `clipback_part`: the 4x case and the story in its FAIL detail.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a stop is always followed by an op before the ring is needed. A step back is an op, so
  the first step after a stop pays one exact seek. **Would break if:** a tile stopped while paused and
  a step from the ring were shown without an op: `clip_show_kept` needs every tile to hold the frame,
  so it goes through the barrier instead, never shows a wrong frame. **DESIGN bet:** D-364.
- **Assumed:** an exact seek costs tens of ms on a stopped tile. **Would break if:** a long-GOP clip
  makes every step on a stopped tile a long decode. That happens only once per stop, since the seek
  anchors the count.
- **Risk:** the race's rate grows with load and speed. A tile that stops on every frame (a very busy
  box at 4x) seeks at every op and keeps only the op frames; the ring helps less but stays right.

## How to verify
- `PARTS=clipback just video-test`: the 4x case's two checks, `NOTE  clipback: T-372 4x: N wraps, M
  count stops before the pause`.
- Three full video suites on testpc: results below.

## Results
- PARTS=clipback on testpc: 0.6.123 9/10 (the D-364 check FAILs), the fix 10/10.
- Three full video suites on testpc with the fix: 456/456 (283 s), 456/456 (280 s), and 480/480
  (297 s) on the build with the tiles bar and the tile buttons; the 4x case's note read 2-4 count
  stops each run, every one anchored again at the pause.
