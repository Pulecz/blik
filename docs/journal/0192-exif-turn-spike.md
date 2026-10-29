# 0192 - S26 exif_turn: an EXIF-turned JPEG without a second picture (FAIL)

- **Date:** 2026-10-29
- **Commits:** (this)
- **Tier:** 3 (spike S26)
- **Decisions:** D-205; none new
- **Done when:** the four ways of spikes/exif_turn/RUN.md measured (peak, time, pixels against
  today's) on the 216 MP turned JPEG and a camera crop; the GPU way costed from the code.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## Why
A phone stores a portrait photo lying on its side and writes "turn it 90 degrees" into the EXIF.
blik decodes the photo, then builds a turned copy; for that moment both copies exist, so a big
turned JPEG needs about twice its size (1749 MB against 924 upright, journal 0188). The spike
asked whether the turn can happen without the second copy at no real cost in time.

## What it found
- **Every way that saves the memory costs time.** Turning the one buffer in place keeps memory
  at 1.09x but takes 4.5x as long: each pixel jumps to a far address. Decoding in 16 strips and
  turning each into place keeps 1.12x but takes 4.1x: libjpeg-turbo re-reads the file from the
  start for every strip. 4 strips: 1.31x memory, 1.67x time.
- **The lossless turn is no shortcut.** libjpeg-turbo can turn the compressed file before it is
  decoded, but it holds the picture twice as compressed blocks (3.14x), takes 3.3x the time,
  and its pixels differ from today's by up to 3 levels, 7 on phone-style 4:2:0 JPEGs.
- **Today's way is fast.** The turn adds about 200 ms to a 216 MP photo; the problem is only
  memory.
- **One way was not measured and could pass:** a decode that hands over 16 rows at a time and
  turns them into place as they come. It needs the older libjpeg interface, which the TurboJPEG
  interface blik uses does not offer.
- **Turning on the GPU** would draw the file's own buffer turned (the view already turns its
  quad for the r key) but every tool that reads the picture as upright would have to learn the
  turn: crop, edits, the strip view, the info view, collage. A medium task, not a decode change.

## Verdict
FAIL: no way meets the bar (peak <= RGBA + 15 %, time <= 1.3x). T-151 builds only what needed
no spike: flips and 180 in place, and for orientations 5 and 7 the flip in place before the
turn (today those make three pictures at once). Orientations 6 and 8 stay as today; the
options go to the owner.

## Assumptions and risks
- **Assumed:** the strips' cost is the re-read of the file, which grows with the strip count.
  **Would break if:** a JPEG with restart markers decoded faster per strip; libjpeg-turbo's
  cropped decode does not use them for skipping, as far as the times show (UNVERIFIED in its
  source).
- **Risk:** the scanline idea is a guess until measured; its single pass could still be slower
  than today's decode if the turned writes thrash the cache.

## How to verify
- spikes/exif_turn/RUN.md's commands; `python -I spikes/exif_turn/summary.py
  spikes/exif_turn/results/2026-10-29-cc0-216mp-turned.log`.
