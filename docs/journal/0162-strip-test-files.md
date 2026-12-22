# 0162 - T-084: tall strip test files from the CC0 frames

- **Date:** 2026-10-16
- **Commits:** this commit
- **Tier:** 2 (a new image set and its bench run)
- **Decisions:** D-156, D-174, D-177
- **Done when:** the set entry in make-sets + SET.toml, a matrix chunk (open + next), a headless
  run that records today's behaviour

> Plain English for an owner who does not read Rust fluently.

## What + why
The media library organizer counted your strips: the typical one is 1600 px wide and 10 to 20
times as tall, comic pages stacked one under another. Your own strips stay private, so the test
strips are built from the ten CC0 camera photos, each scaled to 1600x1200 and stacked
(`bench/make-sets.py --set public-strips`):
- **a:** 5 frames with 40 px white gutters, 1600x6160, PNG: a strip under the 8192 px texture
  limit;
- **b:** 10 frames with gutters, 1600x12360, JPEG: over the limit;
- **c:** 10 frames touching, 1600x12000: no gutter, the hard case for page detection (T-113);
- **d:** an ordinary photo, so the next picture after a strip is a normal one.
All three strips are taller than 3 x their width and 3000 px, so blik-strip-v1 (D-174) calls
them strips.

## Today's behaviour (blik 0.6.40, before the strip view)
Headless run `t084-strips` (n 5): blik shows the whole 6160 px strip shrunk into the window,
in about 114 ms, and the next one in 21-26 ms. swayimg took 240 ms, qView 147 ms. The strip
view (T-085) changes what is shown, so these are the "before" numbers.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** photo frames stand in for comic pages. **Would break if:** comic art (flat
  colour, line art) decodes or detects differently; T-113 adds a drawn test strip if so.

## How to verify
- `python -I bench/make-sets.py --set public-strips`; `python -I bench/chunks.py --run
  t084-strips --redo`.
