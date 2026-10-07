# 0066 - XMP travels into PNG and WebP; camera previews are not "lost metadata"

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-067 (metadata `all`), T-044
- **Done when:** a JPEG's XMP arrives in PNG (iTXt) and WebP (lossy and lossless) outputs,
  its `tiff:Orientation` reset to 1; the MPF preview index no longer counts as lost; tests +
  exiftool read-back.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's 0.6.6 test (H-14) reported "XMP/IPTC/comments not carried 10" for every WebP.
Two parts were wrong. WebP and PNG can hold XMP (keywords, ratings, captions), but blik
never wrote it. And Panasonic's MPF block, the index of the camera's preview pictures, was
counted as lost metadata. A preview picture is not information about the photo.

Now blik reads the XMP packet (from the JPEG's XMP block, or from a PNG / WebP source
through the `image` decoders). It writes the packet as PNG's `iTXt XML:com.adobe.xmp`
chunk, the form exiftool and Adobe use, and as WebP's `XMP ` chunk. WebP is now always
built through blik's own container code, lossless too, so ICC, EXIF and XMP land in the
order the spec wants. Like EXIF, an XMP `tiff:Orientation` is set to 1, because the
pixels are already upright. A JPEG target keeps all of the source's blocks as before, with
the same XMP orientation reset. What still cannot travel to PNG / WebP is IPTC, comments
and vendor blocks, counted as "IPTC/comments/vendor blocks". AVIF still loses ICC and XMP.

## Key files walked
- `crates/blik-core/src/jpeg_meta.rs` - `xmp`, `has_other_metadata`,
  `patch_xmp_orientation`.
- `crates/blik-core/src/encode.rs` - `Meta::xmp`, `png_add_xmp`, `LOST_OTHER`.
- `crates/blik-core/src/webp.rs` - `with_all_metadata` (`XMP ` chunk, VP8X flag 0x04).

## Measured (synthetic, 2026-10-07)
An exiftool-tagged JPEG (XMP Subject "keyword", XMP and EXIF Orientation 6, IPTC City, a
comment) converted to PNG, lossy and lossless WebP: exiftool reads Subject "keyword" in all
three, both orientations 1, `-validate` clean; the summary says "not carried: IPTC/comments/
vendor blocks 1".

## Assumptions + risks (the postmortem ledger)
- **Assumed:** readers find PNG XMP in an uncompressed iTXt before IDAT. **Would break if:**
  a reader wants it elsewhere - exiftool, Adobe and the `image` crate read this form.
- **Assumed:** extended XMP (a second block for packets over 64 KiB) is rare. **Would break
  if:** a file has it - it counts as not carried, never silently dropped.

## How to verify
- `make test` (jpeg_meta.rs `xmp_is_read_mpf_is_not_other_and_orientation_resets`, encode.rs
  `metadata_travels_and_losses_are_named`).
- Owner (H-20, 2026-10-07): XMP Subject `blik-test` on their photo arrived in the webp
  and the png (exiftool printed it twice).
