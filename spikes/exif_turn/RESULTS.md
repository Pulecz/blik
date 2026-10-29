# S26 - exif_turn: RESULTS

**Verdict: FAIL (2026-10-29)**: no way meets T-151's bar (peak <= RGBA + 15 % and time <= 1.3x
today's decode + turn, pixels equal). The two that keep the peak low cost 2.6-4.5x the time:
turning in place (1.09-1.12x RGBA, 3.6-4.5x) and 16 decoded strips (1.12-1.15x, 2.6-4.1x). The
fast ones keep a large peak: 4 strips 1.31-1.34x at 1.22-1.67x. libjpeg-turbo's lossless turn
is worse on both and its pixels differ by up to 3 levels (4:4:4) or 7 (4:2:0). Orientations 5-8
stay as today; the numbers go to the owner.

## Where and how
- 2026-10-29 ~18:30, desktop (Ryzen 9 9950X3D, 32 threads, 94 GB), kernel 7.2.11, the system
  libjpeg-turbo through turbojpeg 1.5.1, image 0.25.10 (blik's versions); release build. The box
  free (`marker.py`); load1 0.85-1.11 over the runs, no rustc at any 5 s sample.
- 3 rounds, each way its own process under `/usr/bin/time`; medians, peak = the largest of three.
  Raw logs in results/ (one per picture); tables by `summary.py`.

## Numbers (ms from the bytes to the turned RGBA buffer, the file read excluded; peak RSS in MiB)
216 MP JPEG, 12000 x 18000, 4:4:4, orientation 6; RGBA 823 MiB:

| way | ms | x today | peak MiB | peak / RGBA | pixels |
|---|---|---|---|---|---|
| (a) today: decode, `imageops::rotate90` | 652 | 1.00 | 1692 | 2.06 | - |
| (b) lossless turn of the file, then decode | 2176 | 3.34 | 2582 | 3.14 | 8.5 M differ, max 3 |
| (c) decode, turn in place (cycles + bitmap) | 2962 | 4.54 | 894 | 1.09 | equal |
| (d) 4 strips | 1086 | 1.67 | 1075 | 1.31 | equal |
| (d) 8 strips | 1605 | 2.46 | 971 | 1.18 | equal |
| (d) 16 strips | 2667 | 4.09 | 921 | 1.12 | equal |

Camera photo cropped to 4859 x 3643, 4:2:0 as phones write it; RGBA 67 MiB:

| way | ms | x today | peak MiB | peak / RGBA | pixels |
|---|---|---|---|---|---|
| (a) today | 51 | 1.00 | 140 | 2.09 | - |
| (b) lossless | 110 | 2.16 | 111 | 1.66 | 1.1 M differ, max 7 |
| (c) in place | 206 | 4.04 | 75 | 1.12 | equal |
| (d) 4 strips | 62 | 1.22 | 90 | 1.34 | equal |
| (d) 8 strips | 83 | 1.63 | 81 | 1.21 | equal |
| (d) 16 strips | 134 | 2.63 | 77 | 1.15 | equal |

The same crop at 4:4:4 (vips's default at Q 90): today 59 ms / 141 MiB; lossless 3.05x / 3.18x,
max 3; in place 3.63x / 1.12x; strips 4 / 8 / 16 at 1.29x / 1.73x / 2.86x and 1.34x / 1.22x /
1.15x.

## What the numbers say
- **Today's turn is cheap in time, dear in memory.** The decode is most of the 652 ms; the
  turned copy costs about 200 ms (journal 0188's matrix: 494 ms upright, 701 turned, through
  blik's selftest) and a whole second picture.
- **In place is slow because it jumps.** Following the permutation's cycles moves every pixel
  once but to a far address each time, so most moves miss the cache (by the access pattern; not
  counted). Peak is RGBA plus a 1-bit-per-pixel
  bitmap (26 MiB at 216 MP).
- **Strips pay for re-reading the file.** libjpeg-turbo's cropped decode starts at the file's
  first byte every time and skips the rows above (it still entropy-decodes them), so N strips
  cost about N/2 whole entropy passes. The strip buffer is RGBA / N.
- **The lossless turn holds the whole picture twice as DCT coefficients**, by the sizes: at
  4:4:4 one set is 216 M x 3 x 2 bytes = 1236 MiB, the source's and the turned one, 2582 MiB in
  all at 216 MP. On 4:2:0 its pixels differ
  more (max 7): the chroma upsampling runs on the turned blocks, not on the turned picture.
- **What could pass, not measured:** a single decode that hands over 16 rows at a time (libjpeg's
  scanline API, `jpeg_read_scanlines`) would turn each block of rows into the final buffer as it
  comes: one entropy pass, a peak of RGBA plus 16 rows. The TurboJPEG API blik uses has no such
  call; it needs the libjpeg API (blik's own FFI to libjpeg-turbo's libjpeg, or a crate on it).
  UNVERIFIED: its time against today's.
- **The GPU turning the texture** (costed from the code, UNVERIFIED): the view already draws the
  picture as a quad turned by `rotation_quarters` (view.rs:142, main.rs:4960, compare.rs:338),
  so drawing a file-order buffer turned costs nothing at draw time. Everything that reads the
  buffer as upright would change: the crop tool and the edits (edit.rs `Orient`), the strip
  view's tile rows, the info view's size, the collage and slideshow, `downscale_to_fit` for the
  texture limit. A medium task with a wide test surface, not a decode change.

## Decision
FAIL: T-151 builds what needs no spike (2 / 3 / 4 in place; for 5 and 7 the flip in place
before the turn, which drops today's third buffer: `rotate90(&flip_horizontal(&buf))` holds
three pictures at once) and keeps 6 and 8 as today. The options with these numbers go to the
owner: keep today's 2x, take strips 4 (1.3x peak, 1.2-1.7x time), or spike the scanline decode.

## Gotchas
- vips writes 4:4:4 at Q >= 90 unless `subsample-mode=on`; phones write 4:2:0. The first camera
  crop was 4:4:4 by accident; both are measured.
- turbojpeg-sys's `size_t` is `u64`, not `usize`: the raw calls need a cast.
- With a cropping region, `tj3Decompress8` writes only the region; the buffer and pitch are the
  region's.
