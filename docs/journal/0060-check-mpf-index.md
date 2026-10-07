# 0060 - `blik check`: trust the camera's own index of its preview images

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-077 (amended a second time)
- **Done when:** a Panasonic-layout file (main image, junk up to a 512-byte boundary, the
  preview there, junk up to the next boundary) checks ok in both byte orders; a cut preview
  and unlisted data warn and say where; the owner's 10 photos check ok (H-19).

> Plain English for an owner who does not read Rust fluently.

## What + why
0.6.11 still warned on all 10 of the owner's photos (H-18). Its hex showed only the start
of the trailer, so the owner ran four read-only commands (exiftool + xxd; structure only).
They showed the real layout. The camera writes an index (the MPF block) that lists the main
picture and the preview with their sizes and positions. Each picture starts on a
512-byte boundary, and the file ends on one. The space in between holds whatever was in the
camera's memory: 258 bytes like `ff ff 07 04 08 06 ...` in one file, 165 bytes of `ff` in
another, and 40 to 331 bytes at the end. 0.6.11 accepted only `00` / `ff` padding, so the
junk tripped it.

check now reads that index. Every preview it lists must be inside the file, must start
where the index says and must walk to its own end within its listed size. Bytes the index
does not account for are fine when a run is shorter than 512 (alignment slack) or pure
padding. A longer unlisted run is a warning that names where it starts and shows its first
bytes - the place the walk stopped, not the trailer start (0.6.11's diagnostic mistake).
Files without an index keep the 0.6.11 rule.

## Concepts explained
- **MPF (Multi-Picture Format).** A CIPA standard: an APP2 block in the main JPEG holding a
  tiny TIFF directory whose MPEntry list gives each extra picture's size and offset; offsets
  count from that directory's own header.

## Key files walked
- `crates/blik-core/src/check.rs` - `mpf_images`, `mpf_entries`, `mpf_trailer`,
  `chained_trailer`, `unexpected`, `CAMERA_SLACK`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** camera slack between MPF pictures is under 512 bytes. **Would break if:** a
  camera aligns to a larger block - its files would warn with the offset and hex, and the
  constant grows. **DESIGN bet:** D-077.
- **Assumed:** a cut-off preview with a whole main picture is a warning, not damage. **Would
  break if:** the owner wants any shortened copy flagged as damaged - one line to change.

## How to verify
- `make test` (check.rs `camera_previews_with_alignment_junk_are_normal`, both byte orders,
  cut preview, unlisted run).
- Owner (H-19, 2026-10-07): the copy with one cut photo = `10 ok, 0 warning, 1 damaged`,
  exit 1 - the 10 good Panasonic photos pass. Tag v0.6.12 -> fd5c90c.
