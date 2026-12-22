# 0507 - compare says which side is active

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-428 (built)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Compare's two strips had the same black bar and the same blue badge (ACTIVE, REF), and a blue number meant "larger"
without saying so. T-511: the active strip stands under a line in the accent colour and its badge has that colour; the
other's is dim. A larger value is in full ink with a plus behind it. The strips take the panel's colour, as every other
bar has, and are 26 points high, 4 more than before.

The line that comes up with compare had all its keys, longer than half the window. It has three now, and `?`.

**One font over the pictures.** The crop's line, the info panel and the rename plate of this release are in the text
font; the status line, the marks' count, CULL ARMED, SLIDESHOW and the grid's counter were monospace beside them. They
follow now. Names in the rename plate stay monospace, since there one name is read against the other letter by letter.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a counter that runs in the text font does not jitter: its digits are all one width. **Would break if:**
  another font comes in whose digits are not.

## How to verify
`python -I scripts/compare-test.py` (the line's colour on both strips, the plus on the larger picture only);
`just look-test`, `just chrome-test` and `just collage-test` for the font.
