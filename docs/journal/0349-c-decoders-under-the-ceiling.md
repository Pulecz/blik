# 0349 - libjpeg-turbo and libwebp under blik's ceiling at their own allocation (T-299)

- **Date:** 2026-11-14
- **Commits:** (this) jpeg_thumb.rs, jpeg_turn.rs, webp.rs and decode.rs's guards, four unit tests
- **Tier:** 2 (a decode refusal that ships; found by T-295's fuzz targets)
- **Decisions:** D-202 (blik's decode ceiling), D-171 (the security audit)
- **Done when:** each wrapper holds the size its C decoder reads to the ceiling before its
  buffer, the decode path checks both readers' sizes and names the limit, a unit test per guard
  fails without it, `just test` passes

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik refuses a picture whose pixels would need more memory than `[perf] decode_max_mb` (D-202),
before any decoder allocates them. It reads the picture's width and height from the file's
header and multiplies. Two of the 15-minute fuzz runs (T-295) found a hole in that:
- the libjpeg-turbo target's 23 KB JPEG made blik allocate 13 GB (50304 x 65480 pixels), and the
  libwebp target's 13-byte stream 1 GB, while the fuzz harness had set a 256 MB ceiling;
- the fast decoders blik puts in front of the image crate (libjpeg-turbo for JPEG, T-081;
  libwebp for still WebP, T-083) never looked at the ceiling themselves. Only the caller did;
- the caller read the size with a different parser: the image crate's. For the WebP stream
  wrapped in a normal RIFF file (34 bytes), the image crate reads 16142 x 0, so zero pixels and
  the check passes; libwebp reads the same bytes as 16142 x 16384 and allocates 1008 MB, then
  its own working memory on top. On 0.6.101 that file opened through the viewer's own decode
  with a 256 MB ceiling and ran past a 1.5 GB memory cap (the process was killed).

The JPEG input was refused by the viewer's path on 0.6.101 (both parsers read it the same
way), so the evidence of a reachable hole is the WebP one. The class is the same for both: a
check is only as good as the size it checks, and here the size came from the wrong reader.

Now:
- each wrapper checks the size its own C library read, right before it makes the buffer
  (`decompress_at`, which libjpeg-turbo's full, scaled and cover decodes all go through; the
  turned-JPEG strips; libwebp's still decode). Over the ceiling it declines, as it already did
  for files it cannot read;
- the decode path asks both readers for the size (the image crate's and the C library's that
  will take the file) and holds each to the ceiling, so the refusal says "needs N MB decoded,
  over the M MB limit ([perf] decode_max_mb)" instead of a format error.

The second reading costs one more header parse per JPEG or WebP (microseconds; no pixels).

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`.ok()?`:** turns a `Result` into an `Option` and returns `None` from the function at once
  when it was an error. The wrappers already answer `None` for "not mine, let the image crate
  try"; a refused size takes the same exit, and the caller's check has named the limit by then.
- **`[a, b].into_iter().flatten()`:** a list of two optional sizes, keeping only the ones that
  exist; the loop checks each. A file one reader cannot size is checked by the other.

## Key files walked
- `crates/blik-core/src/jpeg_thumb.rs` - `decompress_at` holds the scaled size to the ceiling;
  `full_within`, `turbo_size` (libjpeg-turbo's own header reading).
- `crates/blik-core/src/jpeg_turn.rs` - `decode_within`: the turned buffer of a big JPEG.
- `crates/blik-core/src/webp.rs` - `decode_still_within`, `still_size` (libwebp's
  `WebPGetFeatures`, one new `unsafe` block with its SAFETY note; docs/unsafe-inventory.md 215).
- `crates/blik-core/src/decode.rs` - `native_size`, and the dispatch's check of both sizes; the
  test `a_webp_the_two_parsers_size_apart_is_held_to_the_ceiling_by_the_larger` carries the
  fuzzer's bytes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the size a C decoder reads from its header is the size it allocates for. **Would
  break if:** a decoder grows a buffer later from data past the header (progressive JPEG scans do
  not; libwebp's VP8L transforms allocate their own working memory, which the ceiling does not
  count, as for every decoder). **DESIGN bet:** D-202.
- **Assumed:** HEIF, JPEG XL and the image crate's own decoders were already held at their
  allocation (decode.rs's libheif and libjxl paths call `check_size` on their own handle's size;
  the image crate takes `Limits`). Read again for this entry, not fuzzed past 15 minutes.
- **Thumbnails:** the grid's thumbnails and the collage's cells go through the same
  `decompress_at`, so the ceiling holds the scaled size there: a JPEG too big to open at full
  size still gets its 1/8 thumbnail when that fits.

## How to verify
- `cargo test -p blik-core --features libwebp,heif --lib -- held_to_the_ceiling two_parsers`:
  4 pass; with each guard line removed its test fails (checked one guard at a time, 2026-11-14).
- The fuzz targets: `just fuzz 900` no longer reports the turbojpeg or libwebp out-of-memory
  (the rerun is in T-295's journal entry).

## Rust KB feedback
- config-and-ops.md "A library's default limit": a Battlefield added (the check read the size
  with another parser than the decoder that allocates).
