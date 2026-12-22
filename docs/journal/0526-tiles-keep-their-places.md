# 0526 - the tiles keep their places when the bar hides

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-376 (the bar shrinks the tiles while it shows), unchanged

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Two 16:9 videos in a window of 1400 x 800 stood side by side while the tiles bar showed. Once it hid, 36 points came
free, and one above the other was 8 points bigger, so both tiles jumped, and jumped back when the bar returned.

The row proposed a threshold: keep the arrangement unless another is bigger by a fifth or so. That needs a memory of
the last arrangement and a number somebody has to defend. Simpler: the arrangement is always chosen for the area the
shown bar leaves, and then laid out in the area there is. The bar can come and go; the choice never sees it.

`collage::layout_chosen_in` takes both areas. Only `grid` and `best` choose between arrangements; `centre` and the big
tile's share (alt+]) have one each.

## Assumptions + risks (the postmortem ledger)
- **Accepted:** with the bar hidden, the tiles can be a few points smaller than the best fit: 8 of 704 at 1400 x 800.
- **Assumed:** nothing but the bar changes the height for a moment. **Would break if:** another strip comes that
  hides; its area then belongs in `room` too.

## How to verify
`cargo test -p blik-core the_tiles_keep`, and the `tilebar` part of scripts/video-test.py: two tiles at 1400 x 800,
the bar shown, away, shown.
