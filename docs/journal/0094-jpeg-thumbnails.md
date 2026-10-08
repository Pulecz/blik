# 0094 - Grid thumbnails from the camera preview or a scaled decode (T-050, D-109)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-109, O-4, D-013
- **Done when:** thumbnails/s and peak RSS before / after on `--selftest-thumbs`, unit tests (scale
  choice, preview pick, orientation, damaged preview), then the owner's folder (H-31)

> Plain English for an owner who does not read Rust fluently.

## What + why
Until now the grid made every thumbnail the expensive way. It decoded the whole 16 MP photo
(63 MiB of pixels) and shrank it to 256 px. On the owner's 153k folder that gave 53 thumbnails
a second and a 1.9 GB memory peak (journal 0019). The owner asked whether a disk cache is worth
it at all (D-109). The ruling: first make the thumbnail itself cheap, then decide the cache by the
numbers.

A JPEG thumbnail now comes from the first source that works:
1. **The camera's own preview.** Most cameras store small copies inside the file:
   - the EXIF thumbnail, usually 160x120, too small for the grid;
   - on many cameras a bigger image listed in the MPF index (the owner's Panasonic: 1920 px).

   blik takes the smallest one that still covers 256 px and has the photo's shape. A 16:9
   preview of a 4:3 photo would show a different crop, so it is skipped. The preview is the
   camera's rendering of the picture, which is fine at thumbnail size (owner, 2026-10-08).
2. **A scaled decode.** libjpeg-turbo decodes at 1/2, 1/4 or 1/8 of the size, straight from the
   compressed data. blik takes the smallest scale that still covers 256 px.
3. **The full decode,** as before: for a damaged file, a JPEG libjpeg-turbo refuses, or every other
   format.

The photo's EXIF orientation is applied in every case.

## Measured (2026-10-08, the bench set: ten of the owner's 16 MP G80 JPEGs, release build)
The new `--selftest-thumbs` JPEG pass thumbnails up to 100 JPEGs three ways on one thread:

| source | files it served | median per thumbnail |
|---|---|---|
| full decode (before) | 10 / 10 | 65.9 ms |
| camera preview | 10 / 10 | 7.4 ms (9x faster) |
| scaled decode | 10 / 10 | 29.9 ms (2.2x) |

The preview showed the same picture as the photo's own pixels in 10 of 10. The check samples a
16x16 brightness grid, so a preview turned the wrong way or of another picture would score high.

Why the scaled decode saves less: it still reads every compressed block (the Huffman decoding).
Only the last step, turning the blocks back into pixels, gets 64 times smaller.

The 10-file set is too small for a throughput or RSS figure while scrolling. The owner's
153k-folder run (H-31) gives those, against the installed 0.6.23.

## Concepts explained
- **MPF (Multi-Picture Format).** A CIPA standard: an index in an APP2 segment listing extra JPEG
  images appended after the main one. `check::mpf_images` already read it for `blik check`
  (journal 0060); the thumbnailer now reuses it.
- **`Cow` (copy on write).** `previews` returns a mix: the MPF previews are slices of the file
  already in memory (borrowed, no copy), and the EXIF thumbnail is a copy, because the EXIF reader
  owns its own buffer. `Cow<[u8]>` holds either, so one list serves both.

## Key files walked
- `crates/blik-core/src/jpeg_thumb.rs` (new):
  - `thumb`, with `preview_thumb` / `scaled_thumb` for the selftest;
  - `sof_size`, `previews`, `embedded`, `scale_for`, `difference`.
- `crates/blik-core/src/thumbs.rs`: `decode_thumb` reads the file once, tries `jpeg_thumb`, then the
  full decode.
- `crates/blik-core/src/check.rs`: `mpf_images` is now crate-visible; `with_mpf` builds the test
  files.
- `crates/blik/src/main.rs`: `selftest_jpeg_sources`, part of `--selftest-thumbs`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** an MPF preview is stored turned the same way as the photo, so the photo's EXIF
  orientation applies to it. **Would break if:** a camera stores the preview already upright.
  Portrait photos would then show sideways in the grid. **Check:** the selftest's "differ"
  count on the owner's folder (H-31). The bench set has no portrait photo. UNVERIFIED.
- **Assumed:** a preview whose shape matches within 2 % shows the same framing. **Would break
  if:** a camera crops its preview a little. The grid would show a slightly different crop.
  Harmless at 256 px.
- **Assumed:** the camera's rendering is close enough to the file. **Would break if:** the photo
  was edited later and the editor kept the old preview. The grid then shows the photo before the
  edit. blik's own rotate drops nothing, but strip / recompress keep the MPF block (D-075).
  **DESIGN bet:** D-109. The difference check makes such files countable.
- **Assumed:** decoding thumbnails smaller removes the memory peak. **Would break if:** RSS
  stays high for other reasons (the file reads, the thumbnail cache). H-31's peak RSS shows it.

## How to verify
- `just test`: `jpeg_thumb::tests::*` (8 tests).
- `blik --selftest-thumbs bench/images/g80-jpeg`: the source lines above.
- The owner: `sh h31.sh <folder>` (H-31). It runs the installed 0.6.23 and this build on the
  same folder, with counts and times only.
