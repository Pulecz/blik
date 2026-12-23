# 0557 - Brightness and contrast on screen

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-554
- **Decisions:** D-455 (DESIGN 50)

## What + why
A picture too dark to judge can be made brighter on screen, without a copy or an editor. The media library organizer
asked for it for its user; it is blik's own feature and needs nothing between the two programs.

## Concepts explained
- **A curve over the texture.** Each colour value goes through a table of 256 entries on its way to the graphics card.
  The decoded picture is not touched, so nothing else had to be told: the histogram, the loupe and the copies read that
  one.
- **Why not at the draw itself.** egui can multiply a texture by a colour, up to 1, and not add to it. Brighter would
  need a shader of its own for each of the two renderers.
- **mpv for videos.** blik adds the difference to mpv's own two numbers and takes it away at the next file.

## Decision ledger
- **Assumed:** a new upload per key press is fast enough. Fitted pictures are a few megapixels; zoomed in, a large one
  goes up whole.
- **Risk:** at 24 megapixels a held key may stutter.
- **Rejected:** numbers of blik's own. A picture and a video beside each other would answer differently to one key.

## How to verify
`LOOK=tone python -I scripts/look-test.py`: grey pictures, their value read off the screen after each key.
