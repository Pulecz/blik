# 0057 - S12 decoder strictness: FAIL on WebP / AVIF, and blik's JPEG decoder pads silently

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 3 (spike S12)
- **Decisions:** D-076 (T-033 rulings, recorded with the v0.6.9 tag commit); gates T-033
- **Done when:** RUN.md budget set before running; RESULTS.md with a verdict.

> Plain English for an owner who does not read Rust fluently.

## What + why
`blik check` (T-033) is meant to find files damaged by a bad card copy before culling. The
risk: a decoder that quietly fills a missing part with grey makes a damaged file look fine.
The spike built ten kinds of damage (cut-off files, a lost 4 KiB sector, flipped bits, a
broken header) on JPEG, PNG, WebP, AVIF, HEIC, GIF and TIFF test files and ran three
checkers on each: blik's own decoders, stricter ones (libjpeg-turbo for JPEG, PNG with its
checksums) and a structure walk that only reads the file's block layout.

Verdict FAIL against the budget set before the run: for WebP and AVIF a sector of zeros in
the middle of the picture data is reported by nothing. Those formats have no checksum over
the picture data, and the decoders simply decode the zeros. No checker can find it without a
fingerprint taken while the file was still good.

The bigger surprise: blik's JPEG decoder (zune-jpeg, inside the `image` crate) decodes a
JPEG cut at 10 % without any error - it pads the rest. libjpeg-turbo, already linked for the
lossless rotate, reports every truncation and the zeroed sector, at the same speed (17 ms
for a 6 MP JPEG). So `check` must use libjpeg-turbo for JPEG, never the view decoder. The
viewer itself also shows a cut-off JPEG as if it were whole - noted, not changed here.

What works: JPEG (libjpeg-turbo + a marker walk), PNG (checksums catch even one flipped
bit), GIF; for WebP / AVIF / HEIC every truncation and header damage is found (the file's
own size fields disagree with its length). No false alarm on any good file; a JPEG with
camera previews appended after its end and a PNG with trailing bytes only get a warning.

## Concepts explained
- **Checksum.** A number computed from the data and stored next to it; PNG stores one per
  chunk, so any changed byte is caught. JPEG, WebP and AV1 store none for the picture data.
- **Watchdog + catch_unwind.** Each check runs in its own thread; a panic is caught and
  counted as "damaged", and a check that runs past 10 s would count as a hang (none did).

## Key files walked
- `spikes/decoder_strictness/src/main.rs` - fixtures, damage, the three checkers, budget.
- `spikes/decoder_strictness/RESULTS.md` - the table and the numbers.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a lost card sector looks like a 4 KiB block of zeros. **Would break if:** the
  real failure is random garbage instead - then results resemble the bit-flip rows (also
  mostly silent for WebP / AVIF). **DESIGN bet:** D-076.
- **Assumed:** synthetic fixtures behave like camera files. **Would break if:** camera JPEGs
  use restart markers that let libjpeg-turbo resync silently - the owner's H item for T-033
  checks the real folder for false alarms.

## How to verify
- `cd spikes/decoder_strictness && cargo run --release` - prints the table and `VERDICT:
  FAIL (3 budget failures)`, exit 1.
