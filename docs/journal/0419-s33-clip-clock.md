# 0419 - S33: six 4K clips on one clock, a ring of drawn frames (PASS with the map on the decoder's thread)

- **Date:** 2026-11-26
- **Commits:** the `spike: S33 PASS ...` commit (spikes/clip_clock/)
- **Tier:** 3 (spike S33)
- **Decisions:** D-378 (the spike now); DESIGN 32 (piece 4); S29b, S31's bars
- **Done when:** T-263's: every op lands every clip on one frame at one refresh, a step back inside the ring
  within 1.25x of the step forward, a resume drops 0 frames at 6 x 4K

> Plain English for an owner who does not read Rust fluently.

## What + why
The clip compare shows several clips of one scene side by side and must keep them on exactly the same
frame through play, pause, steps, seeks and loops. On libmpv each clip is its own player with its own
clock, and S29, S29b and S29c could not get them to stay in step without drops. S31 found that a step
back is a decode from the keyframe before, so it is slow.

S33 tries blik's own path from DESIGN 32, on S32's decode and draw:
- one clock in the window thread;
- a rule that the screens change only together, in one paint (the barrier);
- each screen keeps the last 40 frames it drew, so a step back shows one of those (the ring).

The clip carries its frame number as black and white bars, so the spike reads every screen's pixels back
and checks that all six show the clock's frame.

The first design dropped frames when playback resumed after a seek and at the loop's wrap. Yet every
frame was there when it was due. The window itself was late: it waited up to 135 ms inside a paint.

The wait is in libav. A decoded GPU frame is handed out before the GPU has finished decoding it, and
turning it into a shareable buffer (a dmabuf) waits for that decode to finish. With that step moved to
each clip's decoder thread, the window only imports finished frames. Every play segment then dropped
nothing:
- all 60 pixel checks agreed;
- a step back took the same 5 ms as a step forward;
- CPU stayed near 0.1 of a core for six 4K clips.

## Concepts explained
- **Barrier:** the window computes one frame number per paint. If any clip lacks it, no screen changes
  in that paint. So a slow clip can delay all six, but it can never put them out of step.
- **Ring of drawn frames:** each screen keeps the textures of its last 40 frames. A step back inside them
  draws nothing new; a step further back seeks every clip to that frame. That is about 2 s here, because
  each decoder starts at the keyframe 2 s earlier.
- **The derive step:** `av_hwframe_map` turns a vaapi frame into a DRM PRIME frame, the dmabuf form
  libplacebo imports. The map waits for the frame's decode, so it belongs on the thread that already
  waits for decodes.

## Key files walked
- `spikes/clip_clock/src/main.rs`:
  - `decoder` (per clip: exact seeks, the loop numbered one lap on, the derive arm);
  - `App::ready` and `App::show` (the barrier);
  - `App::verify` (the bars read back);
  - `App::step` (the script and the per-segment numbers).
- `spikes/clip_clock/src/shim.c` - S32's shim plus `s32_clip_seek` and `s33_derive`.
- `spikes/clip_clock/run.py` - the clip (testsrc2 with S29's bars, the GPU's HEVC encoder), the rig run.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 4K24 stands for the compare's clips; S29b's set was 4K24 too. **Would break if:** the
  clips are 4K60. Six decoders managed about 24 frames a second each, flat out, during a seek. 6 x 4K60
  needs 360 a second, past this GPU's decoder. **DESIGN bet:** DESIGN 32 piece 4.
- **Assumed:** one PC (RX 9070 XT) stands for the fleet. **Would break if:** another GPU's map waits
  differently. The derive pattern only moves a wait, so it should hold on any vaapi driver.
  **DESIGN bet:** D-378.
- **Assumed:** six decoders of one file load the GPU as six different clips would. **Would break if:**
  the driver shares work between identical streams; nothing in vaapi does that.

## How to verify
`cd spikes/clip_clock && cargo build --release --offline`, then from the repo root
`S33_DERIVE=1 python -I spikes/clip_clock/run.py 6`. Each play segment prints `dropped 0`, and the
summary prints the pixel checks and the step times. Without `S33_DERIVE`, the plain arm shows the drops
at the resume after a seek.
