# 0038 - T-001: every HEIF/AVIF was refused since v0.4.2 (plane guard fixed)

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-051 (new), D-004
- **Done when:** every file of the owner's report classified with evidence; the fix ships
  with a test on a synthetic reproducer (TASKS T-001).

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's 36 AVIF files are not damaged and use no exotic feature: libavif and libheif
both read all of them (8-bit, full range; 11 are 1920x1080 YUV444, 10 of them with alpha, 25
are YUV420). Classification: 36 of 36 = blik bug. Read-only `blik --selftest` on the
installed 0.6.0 refused every one with `heif: bad plane geometry (..., 8 bpp)`, as it would
have refused any HEIF or AVIF since v0.4.2.

The cause is one comparison. After libheif decodes an image into one interleaved RGBA
buffer, blik copies it row by row, and before copying it checks that the buffer is shaped
as claimed (68f3585, so a lying file cannot crash the decode thread). One of those checks
wanted "32 bits per pixel", but the libheif-rs field it read is the bits per colour value
(8). The field that holds 32 is `storage_bits_per_pixel`. The check now asks for both: 32
bits stored per pixel, 8 bits per channel - exactly the RGBA8 that blik requests.

The copy moved out of the feature-gated `heif` module into `copy_rgba8_plane`, so its
geometry tests run in every build, and two tiny synthetic AVIFs (16x12, one per group of the
owner's files) are decoded end to end when the `heif` feature is on. `make test` and the
PKGBUILD now test with `--features blik/heif`, the feature set the package ships (D-051).
POSTMORTEM 2026-10-06 has the four-release story.

The owner's quote "Unsupported image format (Error 3)" is not a blik string; it may come
from another viewer or the media library organizer. Open question below.

## Concepts explained (Rust)
- Cargo features: optional parts of a crate, compiled only when asked for (`--features
  heif`). Code behind a feature that the test command does not enable is never tested -
  only the default build ran in `make test` until now.
- `#[cfg(feature = "heif")]` on a test: that test exists only in a build with the feature,
  which is why `make test` has to pass the feature for the AVIF fixtures to run.
- Stride: the byte distance from one row's start to the next. Decoders pad rows (the 16-px
  fixture decodes with stride 256, not 64), so a copy that ignores stride shears the image.

## Key files walked
- `crates/blik-core/src/decode.rs` - `PlaneGeometry`, `copy_rgba8_plane` (the guard + row
  copy), `heif::decode_heif`, tests `rgba8_plane_*`, `avif_*_decodes`.
- `crates/blik-core/testdata/` - `yuv444-alpha.avif`, `yuv420.avif` (generator command in
  the test comment).
- `Makefile` `test`, `dist/PKGBUILD` `check()`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** libheif always hands back an 8-bit RGBA plane for `RgbChroma::Rgba`, also
  for 10/12-bit sources. **Would break if:** a high-bit-depth HEIC/AVIF gets a 16-bit plane
  - then the guard refuses it with a clear message (no crash), and HDR becomes its own
  task. **DESIGN bet:** D-004.
- **Assumed:** two AVIF fixtures stand in for HEIC too (same libheif path, other codec
  plugin). **Would break if:** the HEVC plugin (libde265) is missing or broken on a
  machine - no HEIC fixture, as this machine has no HEVC encoder to make one. **DESIGN
  bet:** D-051.
- **Assumed:** the mutation check is the proof the tests guard this bug: with the old
  comparison put back, 4 of the 7 decode tests fail (both fixtures, two geometry tests).

## How to verify
- `make test` lists `decode::tests::avif_yuv444_alpha_decodes` and `avif_yuv420_decodes`.
- `cargo build --release -p blik --features heif`, then `target/release/blik --selftest
  <folder of HEIF/AVIF>`: no `FAILED` line (the owner's 36: 0 failed; 0.6.0: 36 failed).
  `--selftest-thumbs` on the same folders: 0 thumbs decoded on 0.6.0, all in-window
  thumbs after the fix.
- GUI: open one of the files in the viewer and in `--grid` - the owner's package test.

## Open questions
- Where does "Unsupported image format (Error 3)" come from? Not blik (no such string in
  the source); the owner may have seen it in another viewer or in the media library
  organizer.
