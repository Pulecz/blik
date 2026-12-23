# 0534 - Your HDR answer, and no sorting in the collage

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-440 (amends D-133)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**HDR (H-201).** On the Philips in HDR, blik and mpv side by side on one made picture, blik on the right: "both look the
same". mpv is the reference, so that is a pass and T-526 closes. The script never said so. It asked, and ended with "You
said: n". Scripts now say what an answer means.

**The collage (H-57, open since October).** Closed with a no. The refusal said "not in the collage yet", which promised
something; the word is gone.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one made picture stands for HDR films. Its brightest spot is 440 nits, under the panel's 455, so a film with
  brighter highlights is not judged yet. **Would break if:** such highlights turn into flat patches; `target-peak` in
  mpv.conf is the lever (MANUAL.md, Colour).

## How to verify
`cat h194.log`; in the collage press 1: "move_to_1: not in the collage - close it first (w)".
