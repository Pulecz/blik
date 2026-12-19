# 0458 - the tile's own controls: round 1 picked, round 2 drawn, the organizer asked

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-400 (round 1's picks), D-401 (a canvas approved before a big UI build),
  D-402 (the single view later, behind a switch)
- **Done when:** the picks are ruled and written as rows that wait on round 2's approval
  (H-186), and the organizer has blik's asks (playlist-open times, its buttons by kind, a
  protocol sketch).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner picked round 1 (H-185) and answered eleven questions in chat. The picks change
where things sit, not only how they look: each tile's playback buttons move from the top
row into a strip along the tile's bottom, beside a 24 pt band with the times, the way mpv's
own bar does it; the top row keeps the organizer's buttons and the tile's own. Because that
is a bigger change than a thicker line, the owner set a gate: a big UI ask is drawn and
approved before any build (D-401). So round 2 is a drawing (a private page, page
"Round 2"), and the build rows T-472, T-473, T-479 and T-480 wait on it. The organizer's
slow and instant buttons need its answer first (T-481): how long a new playlist takes to
open sets the ring's cycle and timeout, and only the organizer knows which of its buttons
are toggles, quick actions or slow ones. Those asks went into its pending handoff as a new
point, its older points untouched.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A stepped ring is cheap on purpose:** blik draws a frame only when something changes.
  A ring that fills a quarter each second asks for one frame a second; a smooth one would ask
  for sixty, the very cost B-98 measured blik saving against uosc.

## Key files walked
- `DESIGN.md` 40.11, the ledger; `TASKS.md` (T-472, T-473, T-475, T-476, T-479 .. T-483);
  `TODO_human.md` (H-186).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 24 pt buttons in the strip are large enough to hit (the top row's are 28 pt).
  **Would break if:** the owner's round 2 answer to R2-1 asks for 28; then the strip is 28 pt
  tall and the band sits inside it. **DESIGN bet:** 40.11.
- **Assumed:** the organizer can answer a button (it reads `client-message` today and writes
  to blik's socket). **Would break if:** its handlers cannot tell when a playlist finished
  opening; then the ring ends only at the timeout. **DESIGN bet:** T-481's section.

## How to verify
`just docs-check`; the canvas opens on its Round 2 page with four boards; the organizer's
handoff ends with Point 6 and its reply line.
