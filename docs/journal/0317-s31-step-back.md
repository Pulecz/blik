# 0317 - spike S31: the step back on libmpv (T-259)

- **Date:** 2026-11-13
- **Commits:** 9901a78 (the spike), 3c5a1bb (the ring's wrap, ffprobe's comma), 518bcdb (the
  screen set, arm `ringseek`), (this) the full set, RESULTS.md, DESIGN 27's limit
- **Tier:** 3 (spike S31)
- **Decisions:** D-306 (the step-back spike before the release, libmpv only), D-296 (the clip
  compare's barrier and its exact-seek step back)
- **Done when:** T-259: RESULTS.md's verdict, PASS if an arm steps back within 1.25x of the step
  forward on every tile with all tiles on one frame after each step; else FAIL with the best arm's
  step-back times per clip and tile count, which then ship as a written caveat; a PASS arm goes
  into the clip compare as its own row.
- **Status:** done, FAIL; the caveat is in DESIGN 27.

> Plain English for an owner who does not read Rust fluently. The WHY and the idioms; the diff is
> the commit's.

## What + why
The clip compare steps forward one frame in 10-56 ms but back in 0.7-2.3 s (S29b). The owner asked
for the step back as fast as the forward one, if libmpv can do it before the public release, and
accepted a written caveat if not. S31 tried every way libmpv offers, on synthetic clips with the
frame number as a barcode: mpv's own back step, its back cache, an exact seek with and without
skipping frames, backward playback, and a ring of the frames blik has already drawn.

No way reaches the bar for every step. A frame blik has drawn comes back from the ring in about 10
ms, faster than a step forward. Any other frame costs an exact seek, which decodes from the
keyframe before it: 50 ms to 1.1 s on the laptop, by the keyframe distance and the tile count.
That cost is the written limit in DESIGN 27. Keeping a ring in the shipped compare is the owner's
ruling (about 1.1 GiB of video memory for 60 frames at the rig's window).

The runs went to laptop over exarch's fleet: testpc was off the network and this PC's load check
FAILed (a VM and browsers). The ratio the bar judges, back against forward, is a property of one
box, so the laptop answers it; its absolute numbers are a public user's laptop, not desktop.

## Concepts explained
- **Why a step back is a seek.** Video is stored as keyframes (whole pictures) with many frames
  in between that only describe changes. To show the frame before the current one, a decoder must
  start at the keyframe before it and decode forward. mpv's `frame-back-step` does exactly that,
  at least 0.5 s back, decoding every frame (RESEARCH_libmpv section 8).
- **Frame drop during a seek.** `hr-seek-framedrop` lets the decoder skip frames that no other
  frame depends on while it decodes toward the target. It halved the cost here and landed on the
  right frame every time, though mpv's manual warns it can miss one.
- **The ring.** Every time a tile shows a new frame, blik copies the tile's picture (a GPU-side
  copy, no read back) into one of 60 kept textures. A step back to a kept frame shows that texture
  and asks mpv for nothing. The cost is video memory: 60 copies of the window's pixels.
- **The dry run's bug.** The first kept texture was made in the window's very first frame, before
  the window had its final size. When the ring wrapped back to it, the copy refused the size
  mismatch and returned without moving on, so the ring stopped for good. Remaking the slot at the
  new size fixed it (3c5a1bb); the lesson is in RESULTS.md's patterns.

## Key files walked
- `spikes/clip_stepback/src/main.rs` - the arms (`move_core`), the barrier (`drive`), the ring
  (`keep`), the band reads.
- `spikes/clip_stepback/run.py` - the clips, the matrix, the judge (`judge`, `score`).
- `spikes/clip_stepback/RESULTS.md` - the verdict, the tables, the patterns.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the synthetic clips (fixed keyframe interval, no scene cuts) stand for ffmpegger's
  encodes. **Would break if:** real encodes have much longer keyframe gaps (x264's default is 250
  frames, about 10 s at 25 fps: the 10 s rows cover that). **DESIGN bet:** D-296.
- **Assumed:** the laptop's ratio holds on desktop. **Would break if:** desktop's faster decode moves
  the seek near the forward step. The desktop dry run under load says no: 187 ms back against
  10.6 ms forward at 1080p, one tile.
- **Assumed:** skipping non-reference frames never lands on a wrong frame for ffmpegger's clips.
  **Would break if:** an encode's target is a non-reference B-frame that mpv skips; the band read
  found none in 24 runs of B-frame clips. **DESIGN bet:** DESIGN 27's exact seek.

## How to verify
- The judged numbers per run: `spikes/clip_stepback/results/2026-11-13-laptop-full.json` (and
  `-screen`, `-dry`).
- On a free box: `python -I spikes/clip_stepback/run.py --clips`, then `--set full --arms
  ringseek,seekdrop`, about 6 min on laptop.
