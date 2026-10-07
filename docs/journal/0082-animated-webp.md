# 0082 - Animated WebP output: GIFs keep their animation (T-043)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-098; D-072 (libwebp through blik's own FFI), D-067 (animations skipped unless
  `--first-frame`)
- **Done when:** round-trip tests incl. frame count and delays.

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik convert --to webp -o DIR funny.gif` now writes an animated `funny.webp`: every frame,
each with its own delay, looping forever. Until now an animation was skipped, unless you asked
for its first frame only. Lossy at the WebP quality (80) by default; `--lossless` keeps every
pixel exact. Other targets (JPEG, PNG, AVIF) and `blik shrink` still skip animations unless
`--first-frame`: those formats have no animation, or blik does not resize animations yet.

The encoder is libwebp's own animation encoder (in its companion library libwebpmux, part of
the same Arch package). blik talks to it the same way it already does for lossy stills: a small
hand-written bridge to the C functions.

## Concepts explained
- **FFI struct layout.** The C library takes settings as C structs, so Rust must lay them out
  byte for byte the same. blik copies the field lists from the installed headers. A test checks
  the sizes against what the C compiler reported on this machine (116 / 256 / 44 / 16 bytes);
  if a libwebp update changes a struct, a test fails instead of a file coming out wrong.
- **Frame timestamps.** The encoder gets each frame with its start time; the last call (no
  frame, the end time) tells it how long the last frame shows.

## Key files walked
- `crates/blik-core/src/webp.rs` - `anim::encode` (the bridge; the encoder is freed on every
  path); `anim::tests`.
- `crates/blik-core/src/batch.rs` - `animated_webp` (the convert hook, lost metadata counted,
  the skip reason without libwebp).
- `crates/blik-core/build.rs` - links libwebpmux next to libwebp.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** looping forever matches what people expect of a GIF. **Would break if:** a GIF
  is meant to play once - its own loop count is not read yet (the image crate does not expose
  it).
- **Assumed:** every decoded frame has the full canvas size; the image crate composes GIF
  frames that way. A frame that differs is refused with its number, not written wrong.
- **Assumed:** the struct sizes measured here hold for the owner's libwebp - the same Arch
  package. **DESIGN bet:** D-098.

## How to verify
- `make test`: `webp::anim::tests`:
  - the struct sizes;
  - 3 frames lossy and lossless: frame count, delays 100 / 250 / 400 ms, VP8 vs VP8L chunks,
    frame 0 exact;
  - `batch::tests::animated_gif_is_skipped_unless_first_frame` now also converts to WebP.
- Checked by hand with ImageMagick, which decodes through libwebp: a 3-frame red / green /
  blue GIF converted with `--lossless` compares at 0 differing pixels on every frame, delays
  kept.

  (The unit test's decoder, image-webp, blends later frames with a rounding of 255/256 - 120
  becomes 119 - so it compares those frames within 1.)
- Owner: `h26.sh` converts a generated GIF and shows it playing in blik.

## Owner test (H-26, 2026-10-07)
`h26.sh` converted a 3-frame GIF made by ImageMagick: 3 frames in the WebP, and with
`--lossless` every frame differs from the GIF in 0 pixels (ImageMagick compare, CHECK ok). The
owner watched it play in blik. Tagged v0.6.18.
