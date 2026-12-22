# 0486 - the loupe (T-461)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-414
- **Done when:** look-test's part `loupe` finds the named pixel, its colour and its neighbours where every pixel says its place.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
shift+z shows the pixels around the pointer, each 16 screen pixels wide, the middle one framed, with its place and
its colour in numbers. Two forms, by the owner's pick: a panel under the histogram, and a lens beside the
pointer. The key steps off, panel, lens, off; `[view] loupe` keeps it to one.

It reads the decoded picture, not the screen: at a window's size a pixel on the screen is a mix of several. So
while blik holds only a copy fitted to the window it asks for the full decode, and says "reading the
picture ..." until it is there. In a turned view the squares stand as the eye sees them, and the place is the
picture's own.

## Key files walked
- `crates/blik/src/loupe.rs`: `source_at` (view to picture), `draw_loupe`; `Prefetcher::want_full`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 121 small squares a frame cost nothing beside the picture. Not measured apart.
- **Would break if:** the viewer mirrors a picture without writing it (there is no such view today).
- One picture only: in compare, the collage, a spread, the grid and on a video the key says so.

## How to verify
`LOOK=loupe just look-test`.
