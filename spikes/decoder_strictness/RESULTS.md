# S12 - decoder_strictness: RESULTS

**Verdict: FAIL** (2026-10-07, release build; the harness exits 1 on 3 budget failures - P1:
a zeroed 4 KiB block inside lossy WebP, lossless WebP and AVIF data is reported by nothing.
P2, P3, P4 green.)

Machine: the dev box. image 0.25.10 (zune-jpeg 0.5.15, image-webp 0.2.4 - the same versions
blik's Cargo.lock has), png 0.18.1, turbojpeg 1.5.1 on the system libjpeg-turbo 3.2.0,
libheif-rs 1.1 on libheif 1.23.6, fixtures from ImageMagick 7.1.2.32 (libwebp 1.6.0).
`cargo run --release`, 8.7 s wall including fixture encoding.

## Findings
1. **blik's own JPEG decoder never notices a truncated JPEG.** `image` (zune-jpeg) decoded
   all four truncations (10 / 50 / 90 / 99.9 %) and the zeroed block of both JPEG fixtures
   without an error - it pads. The viewer shows such a file as if it were fine.
   libjpeg-turbo (`tj3Decompress8`, the turbojpeg crate's `decompress`) returns an error for
   all of them: a libjpeg warning ("premature end", "corrupt data") is an error at this API,
   no extra flag needed (the crate API question in RUN.md is answered).
2. **A marker walk catches every JPEG truncation in 0.5 ms** (no EOI), but not the zeroed
   block (zeros are valid entropy-coded bytes). libjpeg-turbo catches the zeroed block too.
3. **PNG is fully covered by its CRCs**: every damage including one bit flip is reported by
   all three checkers (image's PNG decoder checks CRCs already).
4. **WebP, AVIF, HEIC: truncation yes, zeroed block NO.** RIFF / ISOBMFF sizes catch every
   truncation, but a block of zeros inside the VP8 / VP8L / AV1 / HEVC data decodes without
   complaint in every decoder - those formats carry no checksum over the image data. Bit
   flips: mostly silent (lossless WebP noticed 64 flips).
5. **GIF**: truncation and the zeroed block reported (LZW stream breaks); 1 flip silent.
   **TIFF**: truncation reported by the decoder (no structure walk written; uncompressed
   strips), zeroed block and flips silent.
6. Valid fixtures: no false positive in any checker. The quirky ones (a JPEG with a second
   JPEG after EOI, a PNG with 100 bytes after IEND) decode silently and get only the
   structure walk's warning, as budgeted.
7. No panic, no hang in 99 damaged decodes per checker.

## Numbers
Valid-file time, ms (median of 3): JPEG 6 MP baseline A 18.5 / B 16.5 / C 0.5; progressive
87.6 / 67.0 / 0.5; PNG 6 MP 26.9 / 27.1 / 21.6; lossy WebP 6 MP 124.3 / 124.9 / 0.0;
lossless WebP 48.5 / 48.8 / 0.0; AVIF 1 MP 17.2 / 18.0 / 0.0; HEIC 1 MP 38.1 / 38.7 / 0.0.
P4 (JPEG B + C < 300 ms): 17 ms.

| fixture | trunc x4 | zero 4K | 1 / 8 / 64 flips | header |
|---|---|---|---|---|
| JPEG (both) | B, C | B | - / B / B | A, B, C |
| PNG | A, B, C | A, B, C | A, B, C (all) | A, B, C |
| WebP lossy | A, B, C | none | none | A, B, C |
| WebP lossless | A, B, C | none | 64 only (A, B) | A, B, C |
| AVIF, HEIC | A, B, C | none | none | A, B, C |
| GIF | A, B, C | A, B, C | 8 / 64 (A, B) | A, B, C |
| TIFF | A, B | none | none | A, B |

A = blik's view decode, B = strict (libjpeg-turbo for JPEG, png with CRCs), C = structure
walk. The full per-row table is the harness output.

## What T-033 can lift (if the owner accepts the limit)
- JPEG: libjpeg-turbo full decode + marker walk (trailing data = warning). Never zune-jpeg.
- PNG: any decoder (CRCs) + chunk walk for trailing data.
- WebP / AVIF / HEIC: size walk + decode catches truncation and header damage; damage inside
  the compressed data is undetectable without a checksum recorded while the file was good.
