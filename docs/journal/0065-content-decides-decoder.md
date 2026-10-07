# 0065 - The file's bytes choose the decoder, not its name

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-024 (table stake), T-014
- **Done when:** a JPEG named `.heic` or `.svg` and a PNG named `.jpg` or `.avif` decode;
  unit test.

> Plain English for an owner who does not read Rust fluently.

## What + why
blik picked its decoder by the extension first: anything named `.heic` went to libheif and
anything named `.svg` to the SVG renderer, even when the bytes were a plain JPEG (a
misnamed download, a phone export). Those files failed to open. Now the first bytes decide:
a HEIF / AVIF container, then the signatures of JPEG, PNG, GIF, WebP, BMP and TIFF, then an
SVG text start. The extension only breaks the tie for content without a clear signature
(`.svgz` is gzip). `blik fixext` (journal 0067) can then give such files their real
extension.

## Key files walked
- `crates/blik-core/src/decode.rs` - `backend_for`, `looks_like_raster`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no real SVG starts with a raster signature. **Would break if:** never seen; an
  SVG is text.

## How to verify
- `make test` (decode.rs `the_bytes_decide_not_the_name`).
- Owner (H-20, 2026-10-07): a JPEG copied to `renamed.png` opened, and fixext found
  it.
