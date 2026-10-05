# Spike S9 - crop_transform - RUN

Risk: the v0.6.x crop slice (DESIGN sec 5 "Structural edit", O-6) rides on turbojpeg's
TransformCrop, whose semantics the S8 spike only noted, never exercised. The crate doc's
claim ("crop the input image before applying the transform") turned out to be WRONG on the
first run - building the app on it would have cropped the wrong region on every rotated or
EXIF-oriented image. This spike pins: coordinate space of the region (R1), alignment rules
per subsampling (R2, R2c), interaction with imperfect transforms on unaligned sources (R2b),
EXIF composition (R3), metadata survival (R4), and speed (R5).

## Prerequisites
- System libjpeg-turbo with headers (pkg-config `libturbojpeg`); Arch: `libjpeg-turbo`
  3.2.0.
- Rust stable.

## Commands
```
cd spikes/crop_transform
cargo run --release
```

The harness prints one `[PASS]`/`[FAIL]` line per probe and exits nonzero on any FAIL.
Verdict and numbers are recorded in RESULTS.md.
