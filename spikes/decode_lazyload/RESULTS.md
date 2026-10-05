# S2 - decode + lazy-load: RESULTS

**Verdict: PASS (on the <100ms open-to-pixels budget for typical camera JPEG), with
follow-ups.** A 16MP Panasonic G80 JPEG decodes cold in 73ms. Worst-case large PNGs push
past the budget and motivate a scaled/embedded-thumbnail fast path (O-8) for the app - but
the core "fast open" bet holds.

## Environment
- Machine: owner's dev box (Arch Linux); PNG figures measured by Claude on the same repo
  checkout.
- Rust 1.98; image crate 0.25.10 (Cargo.lock); single-threaded decode via the `image` crate.
- Date: 2026-08-26.

## Measurements (open-to-pixels = cold decode of one file to RGBA)

| image | dims | MP | file | open-to-pixels | notes |
|-------|------|----|------|----------------|-------|
| web screenshot PNG | 460x480 | 0.2 | small | 1.744 ms | trivial |
| Panasonic G80 JPEG | 4592x3448 | 15.8 | 8.56 MiB | 73.458 ms | THE typical case; under budget; exif orientation Some(1) |
| test PNG 4K (plasma) | 3840x2160 | 8.3 | 41 MiB | 97.942 ms | worst-case incompressible PNG; real 4K screenshots decode faster |
| test PNG 8K (plasma) | 7680x4320 | 33.2 | 163 MiB | 388.478 ms | 33MP is beyond typical; shows PNG decode scales with pixels |

Folder throughput (owner, 10x G80 JPEGs): scan 10 files in 0.039 ms; sequential decode avg
59.2 ms/image; single background read-ahead thread ~55 ms/image (~18 images/s). A single
thread keeps ahead of normal next/next browsing; fast scrubbing through big JPEGs would want
a decode pool.

## Follow-ups (fold into DESIGN)
- O-8 SCALED DECODE-TO-FIT (biggest win): a 16MP image shown fit-to-window on a 1080p/4K
  screen does not need full-res pixels; libjpeg-turbo decodes JPEG at 1/2..1/8 scale 4-16x
  faster. `image`/zune-jpeg has no scaled decode -> evaluate `turbojpeg` / `mozjpeg` /
  `jpeg-decoder` scaling. Also decode thumbnails at target size, never full then downscale.
- EMBEDDED-THUMBNAIL-FIRST paint: camera JPEGs embed an EXIF preview; decode it
  (near-instant) for the first paint, swap in full-res when the background decode finishes
  (swayimg embedded_thumb).
- DECODE POOL vs single read-ahead thread, for fast scrubbing through large images.

## Decision
- The "fast open" principle is viable with off-the-shelf decode for the common case (camera
  JPEG < 100ms cold, faster warm). The app should still add scaled/embedded-thumb fast paths
  (O-8) so 4K/8K and rapid scrubbing stay snappy. Single read-ahead thread is enough for
  browsing; add a pool later if scrubbing needs it.

## Notes / gotchas
- The 4K/8K test PNGs are `magick plasma:fractal` = incompressible worst case (huge files,
  max decode work); real screenshots compress and decode much faster. Treat them as an upper
  bound, not a typical figure.
- Runtime prints the micro sign for microseconds (std Duration Debug); values copied here
  are in ms to keep the file ASCII (CLAUDE.md).
