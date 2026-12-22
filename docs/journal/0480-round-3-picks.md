# 0480 - the picks of canvas round 3 (H-190, H-191)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-412 to D-418
- **Done when:** each pick is a ledger row and a TASKS row; H-190 and H-191 are out of the queue.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner answered both items on 2026-12-22. H-191, the look tour of 0.6.145: all four answers yes in
two runs, with "theme gray could be a bit darker, no?" and "quickly pressing : did nothing, only after
2nd or 3rd press". H-190, round 3: PIC-A, no slideshow card, ONE-A at 32 pt, both loupes, both filters,
bursts behind a switch.

Three picks changed on the way. A card that names what comes next is of no use in a slideshow, so it
moved to where nothing is said today: the end of a folder. The strip on pictures needed
`single_ui = "blik"` in the drawing; the owner asked whether a single picture would then need a config
line to have any controls, and it should not: the switch is there to keep uosc's polish on videos, and
uosc never draws on a picture. And what changes the grid (the filter's bar, bursts) waits: the owner
pointed out that the grid with the tree was never designed in the four chrome modes.

## The lost `:`
The presses are in h186's log, marked as repeats (`keys=0 repeats=1`), nine in two runs. egui's
`InputState` keeps the held keys in a set by their name, and the name is the typed sign. `:` pressed is
`Colon`; with shift let go first, the release is `Semicolon`, `Colon` stays in the set, and the next
`:` is a "repeat". T-492.

## Key files walked
- `TODO_human.md`, `TASKS.md` (T-492 to T-501), `DESIGN.md` (44, the ledger).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a thumbnail for any place comes fast enough to be of use under a moving pointer. **Would
  break if:** a NAS folder has no thumbnails yet; the words come at once for that case.
- **Assumed:** "the next folder" beside this one is what a culler expects; a photo folder with
  subfolders goes sideways, never down.

## How to verify
`just docs-check`; TODO_human.md holds no H-190 and no H-191.
