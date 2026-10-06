# 0042 - Owner rulings: edit-undo details, v0.7 scope, companions, extras, burst

- **Date:** 2026-10-06
- **Commits:** this commit
- **Tier:** 2 (decide-session, docs only)
- **Decisions:** D-053, D-054, D-055, D-056, D-057, D-058; O-15; R-10 / S11
- **Done when:** every answer of the owner's four question batches is a ledger row with
  its TASKS row; DESIGN sec 5 carries the T-020 design so the code has its section.

> No code changed. The owner asked to be asked "any question you can think of" before T-020
> and v0.7; this entry files the answers.

## What + why
**Edit undo (T-020, D-053).** D-048 said what undo is; four details were open. The owner
ruled: undo never deletes - the cropped version goes to the trash too, then the original
comes back; the last undo record is written to the state folder, so `u` works after a
restart; "memory" mode gets a cap (`[edit] undo_memory_mb`, default 512) and a bigger file
refuses the edit with a message instead of silently losing its undo; tier 2, no spike,
released as 0.6.2. One trap found while grounding the design: blik's existing restore
(`fileops::untrash`) brings back the NEWEST trash item for a path. After "trash the cropped
version", that newest item is the cropped file - so edit undo must restore the specific item
it recorded. DESIGN sec 5 "Undo for destructive edits" has the whole sequence.

**v0.7 (D-054).** Resize and convert were v0.6.x GUI slices, and v0.7's CLI needs the same
two operations - so they are built once, in v0.7, as blik-core ops with a GUI key and a CLI
subcommand each. The crop aspect list and bulk rotate over marks move along. The CLI lives
in the `blik` binary (`blik resize ...`, like `blik init`) and requires `-o DIR`: a batch
never touches its sources.

**What to batch (T-006).** The owner picked nearly every use offered - shrink for the web,
archive recompress, format convert, strip metadata, GIF to WebP/AVIF, PNG squeeze,
auto-orient, rename by date, date folders, sRGB, contact sheet, aspect crop, integrity
check, size-budget encode, lossless JPEG optimize, wrong extensions, RAW+JPEG split, folder
stats, CBZ / PDF packing - and asked to "implement only the truly useful". So T-006 is
research that ends in a ranked cut list (v0.7.0 / later / switchable extra / out), not a
build list.

**Scope (D-055).** The owner clarified D-003: it rules out heavy editing (what GIMP is for),
not organizing. Renaming by capture date and sorting into date folders prepare targets for
culling, so they are in.

**Companions (D-056).** The owner keeps JSON metadata next to images in both naming styles
(`image-1245.json` and `image-1245.jpeg.json`). blik's companion list (files that travel
with an image on move / trash / undo) has no `json`, so these stay behind today. It becomes
a config list with json added by default; ships with T-020.

**Extras on / off (D-057, O-15).** The owner wants a lean core with the extras switchable,
leaning to cargo features (compiled in or out, like `heif`) plus a config key each. Research
first (T-025). The runtime plugin interface (O-9) stays after v1.0.

**Burst grouping (D-058).** No model needed: shots taken within a fraction of a second form
a burst (capture time from EXIF), and a tiny grayscale fingerprint (a perceptual hash) tells
near-identical frames apart. Spike S11 in v0.7 measures how often that merges different
shots or splits one; the owner runs it on real bursts.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the trash crate exposes enough to restore one specific item (its trashinfo
  identity) rather than "newest by path". **Would break if:** it does not - then blik
  records the item itself (trash file name) and restores through the crate's item list by
  that identity; checked first in T-020. **DESIGN bet:** D-053.
- **Assumed:** a 512 MB default memory cap fits the owner's machines. **Would break if:** a
  low-RAM box edits many big files - each edit replaces the previous record, so the cap is
  the peak, not a sum. **DESIGN bet:** D-053.
- **Assumed:** folding resize / convert into v0.7 does not starve the GUI of them for long.
  **Would break if:** v0.7 research drags - then T-002 ships alone as 0.7.0's first slice.
  **DESIGN bet:** D-054.

## How to verify
- DESIGN ledger rows D-053..D-058, O-15, risk R-10, spikes/README S11; TASKS T-020, T-024,
  v0.7 rows (T-002..T-007, T-025, T-026); ROADMAP v0.6 / v0.7 text.
