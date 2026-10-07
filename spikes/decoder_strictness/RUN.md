# S12 - decoder_strictness: RUN

## The risk this answers
`blik check DIR` (T-033, D-076) must tell damaged files from good ones. A plain "did the
decoder return Ok" check may miss damage: libjpeg-turbo turns a truncated JPEG into a
warning and grey padding, and zune-jpeg / image may pad silently too (RESEARCH_batch-uses.md
use 3, UNVERIFIED). Before any app code: which decoder (or structure walk) reports which
damage, does any of them panic or hang, and what does a full check cost per photo.

## Commands
```
cd spikes/decoder_strictness
cargo run --release
```
Prints one table row per format x damage, the false-positive rows, timings, the budget
checks and a final VERDICT line; exit 1 on FAIL.

Fixtures are synthesized on every run under `bench/scratch/decoder-strictness/`
(gitignored): photo-like 3000x2000 (6 MP) JPEG baseline (turbojpeg) + progressive (magick),
PNG and lossless WebP (image), lossy WebP (magick / libwebp); smaller GIF (600x400), TIFF
(1500x1000), AVIF and HEIC (1200x800, magick / libheif) to keep the encode time down. Quirky
but valid: a JPEG with a second JPEG appended after EOI (an MPF-style preview), a PNG with
bytes after IEND. No real image folder is read.

## Damage (seeded, deterministic)
truncate at 10 / 50 / 90 / 99.9 %; a zeroed 4 KiB block at 50 % (a lost card sector); 1 / 8
/ 64 bit flips in the second half; 16 flipped bytes in the first 64 (header).

## Checkers (each in its own thread under catch_unwind and a 10 s watchdog)
- A `view`: blik's decode path as it is - `image::ImageReader` with a guessed format (JPEG =
  zune-jpeg), libheif for HEIF / AVIF.
- B `strict`: JPEG through libjpeg-turbo (`tj3Decompress8`: is a warning an error?), PNG
  with checksums on (`png` crate, explicit), other formats = A.
- C `struct`: a structure walk without decoding - JPEG markers to EOI, PNG chunk CRCs +
  IEND, RIFF size and chunk sizes, ISOBMFF top-level box sizes; trailing bytes after the
  image = a WARNING, not damage.

## Pass/fail budget (set before running)
- P1: for JPEG (both), PNG, WebP (both) and AVIF, the union A or B or C reports 100 % of the
  truncations (4 each) and of the zeroed block.
- P2: no checker reports damage on a valid fixture; the quirky fixtures get at most a C
  warning.
- P3: no hang (watchdog) on any fixture; a caught panic counts as "damaged", never escapes.
- P4: the chosen JPEG combination checks a 6 MP baseline JPEG in < 300 ms (release).
- Bit flips and header flips: measured, not gated (JPEG / WebP data carries no checksum;
  detection is best effort). GIF / TIFF / HEIC: measured, not gated.
