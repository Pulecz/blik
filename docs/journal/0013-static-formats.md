# 0013 - v0.1.x Phase B: static S3-lite formats (SVG, HEIF, AVIF)

- Date: 2026-08-27
- Commits: 17ffb97 (core); this (docs)
- DESIGN refs: D-004; section 6 (S3); section 5

## What + why
Second v0.1.x phase + the S3 format-coverage confirm, done in-tree (blik has real code now,
so no throwaway spike). decode() dispatches by extension then magic bytes to a pluggable
backend:
- image crate (JPEG / PNG / GIF-frame0 / WebP / BMP / TIFF) - as before, EXIF orientation
  applied.
- SVG via resvg (pure Rust, DEFAULT ON): render at intrinsic size (capped 4096px),
  unpremultiply for egui.
- HEIF + AVIF via libheif (the `heif` cargo feature, DEFAULT OFF): decode the primary image
to RGBA. Feature off + a .heic/.avif file -> a clear, non-fatal DecodeError on canvas
("rebuild with --features heif").

## Why heif is an optional feature (not default)
libheif is a C library; making it a build requirement would break the "clone builds
anywhere" story we just fixed by committing vendor/eframe. So the default build is pure-Rust
(image + resvg) and clone-buildable; HEIC/AVIF are one flag away for owners who want them
(they have the system libheif). This is the D-004 pluggable-decoder seam earning its keep.

## Verified (the S3 confirm)
- Default build: SVG + PNG decode; HEIC/AVIF fail gracefully with the rebuild hint.
- `--features heif`: all four decode - PNG ~19ms, SVG ~fast, HEIC ~22ms, AVIF ~23ms
  (2000x1500-source).
- SVG renders correct colors (orange circle on blue: center sampled r=1.0 g=0.65 b=0 =
  orange), so resvg + the premultiplied -> unmultiplied conversion are right.
- Dispatch sniffs magic (SVG <svg / <?xml; HEIF ftyp brand) so extension-less Sources still
  route (the media library organizer).

## Assumptions + risks
- SVG renders once at intrinsic size; zooming past that is not re-rendered crisp (a later
  nicety). Text in SVGs needs a fontdb (not wired), so SVG text may not render; shapes/paths
  do.
- libheif-rs 1.1 links the system libheif (1.23 here). A box without libheif cannot build
  --features heif; that is the point of the feature gate.

## How to verify
- `cargo build --release` (default) then `blik dir-with-svg`; `cargo build --release
  --features heif` for HEIC/AVIF. `blik --selftest <dir>` reports per-format decode + cost.

## Open questions
- Next + last v0.1.x phase: Phase C animation (animated GIF/WebP - the frames model +
  per-frame timing).
