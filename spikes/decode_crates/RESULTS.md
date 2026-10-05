# Decode-crate spike: RESULTS

**Verdict: PASS for `fast_image_resize` as the fit scaler (5x faster than what blik ships -
REQUIRED for decode-to-fit); PASS for a turbojpeg JPEG backend as a v0.8 candidate (30%
faster full decode, DCT scaling for free); FAIL for zune-png (no gain over `png`).**

## Environment
Ryzen 9 9950X3D, Arch, Rust 1.98, release build, 2026-09-01. libjpeg-turbo 3.2.0 (system,
pkg-config). image 0.25.10 (zune-jpeg + png underneath), zune-jpeg 0.5, zune-png 0.5, png
0.17, turbojpeg 1, fast_image_resize 6. One thread; bytes already in memory; 20 runs each
after two warm-ups.

## Measurements (median / p95 ms; `--fit 3440x1416` = the bench output's draw region)

| file | variant | median | p95 | out dims |
|---|---|---|---|---|
| P1260112.JPG | image 0.25 (ships) | 71.7 | 72.9 | 4592x3448 |
| P1260112.JPG | zune-jpeg 0.5 direct | 63.8 | 64.5 | 4592x3448 |
| P1260112.JPG | turbojpeg 1/1 (libjpeg-turbo 3.2, DCT scale) | 49.5 | 50.4 | 4592x3448 |
| P1260112.JPG | turbojpeg 1/2 (libjpeg-turbo 3.2, DCT scale) | 41.7 | 42.1 | 2296x1724 |
| P1260112.JPG | turbojpeg 1/4 (libjpeg-turbo 3.2, DCT scale) | 39.1 | 39.4 | 1148x862 |
| P1260112.JPG | scale: image::imageops Triangle (ships) | 91.7 | 97.9 | 1886x1416 |
| P1260112.JPG | scale: fast_image_resize 6 Bilinear | 18.9 | 21.7 | 1886x1416 |
| P1260112.JPG | scale: fast_image_resize 6 Box | 17.4 | 17.7 | 1886x1416 |
| P1260112.JPG | scale: fast_image_resize 6 SuperSampling(Bilinear,2) | 21.4 | 22.9 | 1886x1416 |
| P1260713.JPG | image 0.25 (ships) | 60.8 | 61.9 | 4592x3448 |
| P1260713.JPG | zune-jpeg 0.5 direct | 52.7 | 53.1 | 4592x3448 |
| P1260713.JPG | turbojpeg 1/1 (libjpeg-turbo 3.2, DCT scale) | 43.4 | 43.8 | 4592x3448 |
| P1260713.JPG | turbojpeg 1/2 (libjpeg-turbo 3.2, DCT scale) | 35.8 | 36.5 | 2296x1724 |
| P1260713.JPG | turbojpeg 1/4 (libjpeg-turbo 3.2, DCT scale) | 32.8 | 33.4 | 1148x862 |
| P1260713.JPG | scale: image::imageops Triangle (ships) | 91.5 | 96.1 | 1886x1416 |
| P1260713.JPG | scale: fast_image_resize 6 Bilinear | 17.4 | 17.9 | 1886x1416 |
| P1260713.JPG | scale: fast_image_resize 6 Box | 17.0 | 17.5 | 1886x1416 |
| P1260713.JPG | scale: fast_image_resize 6 SuperSampling(Bilinear,2) | 21.3 | 23.8 | 1886x1416 |
| Screenshot 2026-08-15 (tall PNG) | image 0.25 (ships) | 24.0 | 24.8 | 1342x11035 |
| Screenshot 2026-08-15 (tall PNG) | png 0.17 direct | 19.4 | 19.9 | 1342x11035 |
| Screenshot 2026-08-15 (tall PNG) | zune-png 0.5 | 25.0 | 25.6 | 1342x11035 |
| Screenshot 2026-08-15 (tall PNG) | scale: image::imageops Triangle (ships) | 29.6 | 32.1 | 172x1416 |
| Screenshot 2026-08-15 (tall PNG) | scale: fast_image_resize 6 Bilinear | 14.8 | 15.3 | 172x1416 |
| Screenshot 2026-08-15 (tall PNG) | scale: fast_image_resize 6 Box | 14.9 | 16.3 | 172x1416 |
| Screenshot 2026-08-15 (tall PNG) | scale: fast_image_resize 6 SuperSampling(Bilinear,2) | 6.7 | 7.6 | 172x1416 |
| Screenshot 2026-08-22 (small PNG) | image 0.25 (ships) | 1.4 | 1.4 | 1343x1268 |
| Screenshot 2026-08-22 (small PNG) | png 0.17 direct | 1.4 | 1.5 | 1343x1268 |
| Screenshot 2026-08-22 (small PNG) | zune-png 0.5 | 1.8 | 2.1 | 1343x1268 |

## Reading, blunt
- The SCALER is the story, not the decoder. `image::imageops::resize` (Triangle) takes 92 ms
  to bring a 16 MP frame to fit - longer than decoding it (72). blik runs exactly this on
  the UI thread today for anything over the 8192 texture limit (`downscale_to_fit`, journal
  0017), and the thumbnail pool runs it per thumb. `fast_image_resize` Box does the same job
  in 17 ms (5.3x), Bilinear 18 ms; on the tall PNG its SuperSampling mode is 6.7 ms vs 30.
  Decode-to-fit at ~90 ms per neighbour would have eaten the riffle; at 17 ms it is a fifth
  of a decode.
- JPEG: image's `to_rgba8()` conversion costs ~8 ms on top of zune-jpeg (72 vs 64): decoding
  straight to RGBA through zune-jpeg's own option is a free 11%. libjpeg-turbo is another
  22% under that (49 vs
  64) and its DCT scaling decodes at 1/2 in 42 ms = a 2296x1724 frame that already fits a
  3440-wide draw region - full decode + scale (72 + 17 = 89) becomes 42 + ~4. Below 1/2 it
  saves little (the entropy decode dominates), so 1/2 is the useful notch.
- PNG: `png` 0.17 direct 19 ms vs image 24 (the RGBA expansion again); zune-png 25 - no
  gain. The tall screenshot decodes in ~20 ms in every crate; nothing to fix there
  (BENCHMARKS.md "1.5x" reading already withdrawn in c50e37d).

## Decision
- v0.4.2 (now): `fast_image_resize` 6 (pinned) replaces `image::imageops::resize` in
  blik-core `downscale_to_fit` - the fit-scale step of decode-to-fit, the max_tex clamp, and
  the thumbnail pool all go through it. Box for downscale (cheapest, fine for a cache entry
  the GPU samples with LINEAR).
- v0.8 (decoder round, behind the `Decoder` trait): a turbojpeg backend with DCT 1/2 when
  the fit target is at most half the image on both axes (49 ms full / 42 ms half vs 72
  today); until then the cheap 11% - zune-jpeg decoding straight to RGBA instead of
  `to_rgba8()` - is a blik-core change that needs no new backend and can ride in v0.4.2 if
  the decode.rs diff stays small.
- zune-png: dropped.

## Gotchas found
- zune 0.5 decoders take a `Read + Seek` (a `Cursor`, not `&[u8]`); dimensions come from
  `dimensions()`.
- turbojpeg's `pkg-config` feature links the system libjpeg-turbo (3.2 here); the default
  `cmake` feature would build a vendored copy - a packaging question for v0.8 (Arch has
  libjpeg-turbo in base).
- fast_image_resize's `SuperSampling` wins only on extreme aspect ratios (the 64:1 downscale
  of the tall PNG); Box / Bilinear are the general choice.

## Follow-ups folded elsewhere
- DESIGN O-8: scaler decision + the turbojpeg v0.8 candidate; journal 0024 carries the
  numbers.
- BENCHMARKS.md "Reading": JPEG decode 61-72 ms in blik's crate vs 43-49 ms libjpeg-turbo on
  the same bytes = the honest cross-viewer decode gap (~1.4x), measured on identical input
  for the first time.
