# 0017 - two daily-driver bug fixes: static webp + huge-image crash

- Date: 2026-08-27
- Commits: c8c8b3c (core), 0b489c1 (bin); this (docs)
- DESIGN refs: sections 4/5 (decode/formats), D-010, O-8

## What + why
Owner daily-drove the installed blik and hit two real failures, both fixed here.

1. **Static webp would not decode.** A VP8X + VP8 + (malformed) EXIF webp with NO `ANIM`
   chunk was routed through the ANIMATION decoder (`image`'s `into_frames`, which needs ANMF
   frames) -> failure. Fix: `webp_is_animated()` scans the RIFF chunks for `ANIM`; only then
   use the frame decoder. Static webp -> the plain `image` decode + EXIF orientation
   (tolerant - a malformed EXIF makes `read_orientation_bytes` return None, so it still
   decodes). The bad EXIF mpv warned about was a red herring; blik never read webp EXIF on
   the anim path.

2. **A tall PNG (1342x11035) PANICKED.** wgpu's default `max_texture_dimension_2d` is 8192
   (the GPU supports 32768, but wgpu's default is conservative); blik uploaded the full
   image as one texture -> validation panic, a crash. Fix: `blik-core::downscale_to_fit`;
   the bin reads the device limit and downscales any frame exceeding it before the texture
   upload, keeping the REAL dims for fit + the info overlay (the quad samples the lower-res
   texture). No crash; the image renders.

3. **--verbose now prints decode failures to stderr** (`cannot decode <path>: <err>`) -
   terminal visibility.

## Concepts explained
- Why a static webp broke: the image crate has two webp paths - a static decode and
  `into_frames` (animation). `into_frames` on a webp with no ANMF frames fails; routing ALL
  webp there was the bug. Detect real animation (the `ANIM` chunk) before choosing the path.
- GPU texture limits: a GPU texture has a max side (8192 by wgpu default). An 11035px image
  cannot be a single texture. Downscaling to fit is the v0.1.x fix; O-8 (scaled DECODE +
  full-res on zoom) is the real answer for pixel-accurate huge images.

## Verified
- webp: the owner's 1080x2340 file decodes (selftest; it was failing before);
  `webp_is_animated` unit-tested.
- huge png: the 1342x11035 file decodes + downscales + uploads + RENDERS on release with no
  wgpu panic (center-column content confirmed by screenshot).
- cargo test 15; ascii + fmt clean; release + `--features heif` build.

## Assumptions + risks
- Downscale is bilinear (Triangle) - fine for display; 1:1 on a downscaled huge image is
  slightly soft (O-8 later). The GPU limit is queried at startup (fallback 8192).

## How to verify
- `blik --verbose <static.webp>` decodes; `blik <11000px.png>` opens without crashing
  (overlay `i` shows the real dims).

## Next
- v0.3 thumbnail/grid view (owner's pick).
