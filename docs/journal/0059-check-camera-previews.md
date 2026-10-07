# 0059 - `blik check`: camera previews behind padding are normal

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-077 (amended: padding and chained previews are normal)
- **Done when:** a JPEG followed by 0x00 / 0xFF padding and one or more whole JPEGs checks
  ok; a cut-off preview or other data warns, naming the byte count and the first bytes in
  hex; owner H-18 shows 10 ok on their test folder.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's package test of 0.6.10 (H-17) flagged every one of their 10 good Panasonic
photos with "N bytes after the end of the image". The cut-off copy was still found
correctly, but a check that warns on every good photo is useless, so 0.6.10 was not tagged.

The camera stores preview images after the end of the main picture (the MPF block that
strip removes). The 0.6.10 rule accepted that only when the preview started IMMEDIATELY
after the end marker. The owner's files evidently have something in between - most likely
padding bytes. The agent does not read the owner's files, so this is UNVERIFIED. The new
rule skips padding (zero or 0xFF bytes), walks each preview JPEG to its own end, and repeats
until the file ends. Padding plus whole previews = ok. A preview that is cut off is a
warning. Anything else is a warning that now names the first bytes in hex ("at +8: 4d 50 46
00 ..."). If some camera's layout is still not covered, the warning line itself shows what
is there, and no extra diagnostic round is needed.

## Key files walked
- `crates/blik-core/src/check.rs` - `jpeg_walk` (main image, then the trailer walk),
  `jpeg_end` (one JPEG to its EOI), `trailing` + `hex`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** what follows the main image is padding and whole JPEG previews. **Would break
  if:** a camera stores another kind of block there - the warning then shows its first
  bytes, and the rule can be extended from that. **DESIGN bet:** D-077.

## How to verify
- `make test` (check.rs `padded_and_chained_camera_previews_are_normal`, the hex in the
  junk-trailer test).
- Owner (H-18, 2026-10-07): still 10 warnings on the 10 good photos (the cut copy damaged,
  exit 1). The hex showed the trailer start only (`ff ff ...`). 0.6.11 NOT tagged; the
  owner's structure diagnostic and the fix are journal 0060.
