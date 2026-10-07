# 0073 - Bulk rotate over marks: how other tools handle unaligned JPEGs (T-005)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2 (research)
- **Decisions:** D-043 (research first); builds on D-038, D-061, D-075
- **Done when:** findings in a RESEARCH file, PROPOSED line for the owner.

> Plain English for an owner who does not read Rust fluently.

## What + why
Rotating many JPEGs at once hits a corner case. A JPEG can only be turned without loss if
its width and height fit its 8 or 16 pixel blocks. Phone and camera photos usually fit;
crops and screenshots often do not. RESEARCH_bulk-rotate.md lists what nine other tools do
when a marked set mixes both kinds:
- Most trim a strip of pixels without saying so: exiftran, Geeqie, XnView MP, IrfanView.
- Some re-encode without saying so: digiKam, Shotwell.
- The newest gThumb only changes the orientation tag.
- The old gThumb asked once per image.

No tool shows one summary for the whole set before acting. blik can, because it already
has the pieces: the alignment check reads only the file header, `blik orient` counts what
it skips, and edit undo records each write. The PROPOSED line asks the owner to rule:
- the write keys act on marks;
- one prompt with counts, shown only when something is not lossless;
- no trim;
- the whole set is one undo step.

## Concepts explained
- **MCU (minimum coded unit).** The pixel block a JPEG is stored in: 8x8, or 16x16 with
  colour subsampling. A lossless turn moves whole blocks; a partial block at the edge
  cannot move, so it is trimmed, left wrong, or the photo is re-encoded.
- **Orientation tag.** An EXIF number that tells viewers to show the stored pixels turned.
  It is lossless, but only as good as the software that reads it.

## Key files walked
- `crates/blik-core/src/edit.rs` - `write_transform` (JPEG / PNG only), `upright_jpeg`.
- `crates/blik-core/src/batch.rs` - `SKIP_UNALIGNED`, the counted skip of `blik orient`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the header read is enough to know if a turn is lossless (dimensions +
  sampling factors). **Would break if:** turbojpeg refuses a turn for another reason, such
  as progressive edge cases. The write then fails per file and is counted as failed, not
  silently re-encoded.
- **Assumed:** the gThumb master source reflects its next release; the 3.x dialog is from
  bug reports. **Would break if:** the rewrite changes before release - only finding 5
  moves.

## How to verify
RESEARCH_bulk-rotate.md cites a source per tool. nomacs and the exact IrfanView dialog are
marked UNVERIFIED.
