# 0485 - a picture's strip, in a tile and alone in the window (T-483, T-449, T-457)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-412
- **Done when:** look-test's part `strip` drives it in the single view, video-test's `tilebuttons` in a view tile.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A video tile has had its own strip since 0.6.144; a picture had two words in the row at the tile's top, and
alone in the window nothing at all for the mouse. Both have the strip now, with a picture's parts: previous, the
slideshow's play and pause, next, a band, the slideshow's seconds.

The band means the folder, not time. It is filled up to the shown picture's place, says "118 / 340" and the name,
and a press or a drag goes to the picture under the pointer. A plate over it has that picture's thumbnail. The
plate has its full size at once and the thumbnail comes into it: while the pointer runs along the band
the plate stands still instead of jumping in height with each picture read.

A place between the buttons is empty on purpose, where a video has back and forward: in a mixed folder next
stays under the pointer when the list goes from a picture to a video.

It shows as on a video tile: 2 s after the last move, and while the pointer rests on it. Alone in the
window only a move in the bottom quarter counts, so looking at a picture with the mouse in hand shows nothing.
A press on it is no click on the picture (which would step), and the wheel on it does not zoom.

## Key files walked
- `crates/blik/src/picture_strip.rs`: `layout`, `picture_strip_layout` (whether it shows), `picture_strip`.
- `crates/blik/src/glyph.rs`: the icon button and the two waits, moved out of the video tiles so a build without
  videos has them; `video_tiles/buttons.rs`: the row of a view tile leaves the three buttons to the strip.
- `Thumbnailer::set_want` with one item: the newest place asked for replaces the one before.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the grid is not on screen with the strip, so the strip may take over the thumbnail queue. **Would
  break if:** a view ever shows both.
- **Assumed:** 32 pt at the bottom that no longer steps on a click is no loss: the strip shows only near it.
- A controller that reads the tile row's lines finds previous, pause and next on `picture strip at` now.

## How to verify
`LOOK=strip just look-test`; `PARTS=tilebuttons just video-test`.
