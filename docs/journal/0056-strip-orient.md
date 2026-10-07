# 0056 - `blik strip` and `blik orient`

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-075 (D-064, D-066, D-067, D-038)
- **Tag:** v0.6.9 -> f449d9b (owner package test H-16, 2026-10-07)
- **Done when:** strip removes everything but ICC from JPEG / PNG / WebP without decoding (a
  rotated photo keeps an Orientation-only EXIF), `--gps-only` removes only GPS with no
  coordinate bytes left; other formats skipped + counted; orient turns JPEGs losslessly and
  resets Orientation, skips an unaligned JPEG unless `--allow-lossy`, re-encodes PNG
  losslessly, copies upright files; `-o DIR`, own names, never overwrite; byte-level tests +
  CLI tests.

> Plain English for an owner who does not read Rust fluently.

## What + why
Two more PRODUCE commands (D-066): like shrink and convert they read the sources and write
new files into `-o DIR`, but under the SAME names and in the same format.

`blik strip` is for sharing: it removes what a photo says about you without touching the
picture. A JPEG is a list of tagged blocks ("segments"); strip copies the ones the picture
needs - the JFIF header, the ICC colour profile, Adobe's colour-transform note, the
quantisation and Huffman tables, the compressed scan - and leaves out EXIF, XMP, IPTC,
comments and the camera's preview images (Panasonic's MPF block and the extra pictures
stored after the end of the main image). PNG and WebP are lists of "chunks" and get the same
treatment. Nothing is decoded or re-encoded, so the pixels are bit-for-bit the same (the
end-to-end run below compares them). A photo whose Orientation tag is not 1 would show
sideways without it, so strip writes a tiny new EXIF block holding only Orientation (the
owner's ruling said "auto-orient first"; the approved plan swapped that for this, because it
keeps the pixels untouched and needs no lossy fallback - `blik orient` then `blik strip`
gives an upright file with no EXIF at all).

`--gps-only` removes only the position. The GPS fields live in their own directory inside
EXIF; strip unlinks it AND overwrites the directory and every value it points to with zeros,
so the coordinates are not left behind as unreferenced bytes. XMP and the camera previews go
too, because either can carry its own copy of the position; dates, camera, comments and IPTC
stay. Files without GPS are counted ("had no GPS").

`blik orient` turns photos upright by their Orientation tag and resets the tag to 1, for
programs that ignore it. JPEG goes through the same lossless libjpeg-turbo turn the viewer's
rotate keys use (lifted out of `edit` into byte-level helpers, behaviour unchanged). A JPEG
whose size is not a multiple of its 8 / 16 px blocks cannot turn losslessly; the owner ruled
skip + count, and `--allow-lossy` re-encodes those at `[edit] jpeg_fallback_quality` (95). A
PNG is decoded upright and written as PNG again (lossless by nature; its text chunks are
counted as not carried). WebP / AVIF / HEIF would need a lossy re-encode and are skipped; an
upright file of any format is copied byte for byte.

## Concepts explained
- **TIFF directory (IFD).** EXIF is a small TIFF file: directories of 12-byte entries (tag,
  type, count, value or an offset to it). Removing GPS = removing one entry from the first
  directory and zeroing the GPS directory and its values, without moving anything else (all
  other offsets stay valid).
- **MCU.** A JPEG stores the picture in 8 x 8 or 16 x 16 pixel blocks; a lossless turn moves
  whole blocks, so a partial block at the edge makes it impossible.

## Key files walked
- `crates/blik-core/src/strip.rs` - `strip`, the JPEG / PNG / WebP filters, `remove_gps`.
- `crates/blik-core/src/edit.rs` - `upright_jpeg`, `jpeg::transform_bytes`,
  `jpeg::reencode_bytes`.
- `crates/blik-core/src/batch.rs` - `Op::Strip`, `Op::Orient`, `strip_one`, `orient_one`,
  `Outcome::Skipped` counted per reason.
- `crates/blik/src/cli.rs` - `FIX_USAGE`, the `strip` / `orient` words.

## Measured (synthetic, 2026-10-07)
Five magick-made files tagged with exiftool (Make, DateTimeOriginal, GPS, XMP, comment, IPTC
City; four with Orientation 6; one 100x70 = unaligned):
- `strip`: 5 written, 4 kept Orientation only. exiftool finds only JFIF + an IFD0
  Orientation; `exiftool -validate` reports no warnings.
- `--gps-only`: 5 written, GPS removed 5. GPS fields 0, DateTimeOriginal / Make / comment /
  IPTC City kept, XMP gone.
- Pixels identical to the sources (`magick compare -metric AE` = 0 for all 10).
- `orient`: 2 written, 1 copied, 2 skipped (1 unaligned, 1 webp). The JPEG is 96x160 with
  Orientation 1, the PNG 30x40, Make kept everywhere. `--allow-lossy` re-encoded the
  unaligned one to 70x100.
- Tests: 232 with heif + libwebp, 197 in the pure-Rust core build; clippy clean both ways.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a JPEG's needed blocks are the JFIF header, ICC, Adobe APP14 and the non-APPn
  markers. **Would break if:** some camera stores decode-relevant data in another APPn -
  never seen; the end-to-end decode comparison would show it. **DESIGN bet:** D-075.
- **Assumed:** GPS lives in the EXIF GPS directory and in XMP. **Would break if:** a maker
  note holds coordinates (some write a city / landmark name, not coordinates) - `--gps-only`
  keeps maker notes; the default strip removes them. **DESIGN bet:** D-075.
- **Assumed:** bytes after the main image's end are previews or vendor data. **Would break
  if:** a motion photo keeps its video there - strip drops it (in both modes); the owner's
  cameras are not phones. **DESIGN bet:** D-075.

## How to verify
- `make test` (strip.rs: JPEG / PNG / WebP filters both modes, both byte orders, orphan
  coordinate search, broken files; edit.rs: all 8 orientations, unaligned; batch.rs: strip /
  orient jobs; `tests/cli_strip.rs`).
- Owner (H-16, 2026-10-07, their 10 test photos, aggregate only): `strip` 10 written,
  62.4 -> 55.1 MB (7.3 MB of metadata, mostly Panasonic's MPF preview images), 1 kept
  Orientation only; `--gps-only` 10 written, 62.4 -> 55.6 MB, had no GPS 10; `orient` 1
  written (lossless) + 9 copied, 0 skipped. exiftool counts: 0 files with Make after strip,
  0 with GPS and 10 with DateTimeOriginal after `--gps-only`, 0 with Orientation != 1 after
  orient. No packaging change since 0.6.7, so no built-package namcap (D-062).
