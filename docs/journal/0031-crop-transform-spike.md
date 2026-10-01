# 0031 - spike S9: crop transform semantics (the doc was wrong)

- Date: 2026-10-01
- Commits / spikes: spikes/crop_transform/ (this commit)
- DESIGN refs: sec 6 S9 entry, sec 5 "Structural edit" (crop slice), O-6

## What + why
Before building the v0.6.x crop slice, the SPIKE GATE demanded proof of how turbojpeg's
TransformCrop actually behaves - S8 only noted it exists. Good thing: the very first probe
showed the turbojpeg crate's documentation is WRONG about the one fact the whole feature
design hangs on. The doc says the crop is applied "before the transform" (so a rect would
need remapping from screen space back into the stored file's coordinates - inverse-rotation
math the first harness even implemented). Reality: the op runs first and the crop region is
cut from the RESULT. That is the best possible answer for blik: the rectangle the user draws
on screen is exactly the rectangle the library wants. No mapping, no mistake surface.

## Concepts explained (Rust / Wayland / GPU / terminal)
- MCU grid: JPEG stores pixels in compression blocks (16x16, 16x8 or 8x8 depending on color
  subsampling). A lossless crop can only START on a block corner - the blocks to the left and
  above are simply dropped, nothing is re-encoded. The WIDTH and HEIGHT are free: a JPEG is
  allowed to end mid-block. So only the top-left corner snaps, up to 15 px.
- Grid swap: when the crop happens on a rotated view (EXIF or the r key), the blocks are
  checked in the ROTATED image, whose blocks are the originals turned 90 degrees - a 16x8
  block becomes 8x16. The snap grid the UI shows must swap with the rotation.
- One hard edge found: a rotate on a JPEG whose edges are not block-aligned is imperfect
  (S8), and cropping does not rescue it - the whole image is rotated before the crop. Such a
  file crops fine UNROTATED; rotating it is the separate warn-then-re-encode flow (0030).

## Key files walked
- spikes/crop_transform/src/main.rs - the probe harness (R0-R5): rect mapping reference,
  order-of-operations proof, alignment per subsampling, EXIF composition, APP1 survival,
  24MP timings.
- spikes/crop_transform/RESULTS.md - Verdict: PASS, the numbers, and the decisions the app
  build takes (display rect as-is, origin-only snap, grid swap, EXIF dims left stale).

## Assumptions + risks (the postmortem ledger)
- Assumed: libjpeg-turbo keeps the op-then-crop order. Would break if: a future major
  changes it (the crate doc already disagrees with the library, so the order is pinned by
  OUR test, not by anyone's docs). DESIGN bet: S9 entry; the app's unit tests re-prove the
  order on every run.
- Assumed: EXIF pixel-dimension tags going stale after crop is harmless (decoders read the
  real SOF dimensions). Would break if: some tool trusts EXIF dims over the bitstream.
  DESIGN bet: recorded limitation in S9; revisit on a real complaint.

## How to verify
```
cd spikes/crop_transform && cargo run --release
```
Prints [PASS] per probe and `VERDICT: PASS`; exits nonzero otherwise.

## Open questions
None new; the crop slice proceeds (journal 0032).
