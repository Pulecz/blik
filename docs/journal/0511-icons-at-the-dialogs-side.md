# 0511 - icons at the Open dialog's side

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-427 (the Open dialog)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner looked at 0.6.148 (H-196, every answer yes) and missed one thing: the rows at the dialog's side, home, the pictures
folder, the mounted disks and the recent folders, had no icon, while the list beside them has one on every row.

- **Four icons**: a house, a picture, a disk, a folder. They come from the font the list's own icons come from, so the two
  match. The picker draws a side row as one text, so the icon is the start of that text.
- **A row stays on one line.** With the icon in front, a disk's name no longer fitted in the 150 points the side starts with,
  and the icon stood alone over the name. The side takes the width of its longest row now, up to the 250 points the picker
  allows. The picker has no setting for that: egui's own rule for text that does not fit is set to "do not break" while the
  dialog draws, and put back after.
- **A name too long for 250 points** is cut in its middle with `...`, measured in the font it is drawn in (`fit_middle`, the
  info panel's helper). Measuring needs egui's context, so the functions that open the dialog take it now.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nothing else in the dialog relied on text breaking over lines. **Would break if:** the picker gets a part that
  does; the middle list cuts its names itself, the path field and the error line ask for their own way.
- **Assumed:** the emoji font egui ships keeps these four signs. A unit test asks the font for each.

## How to verify
`cargo test -p blik --bin blik -- a_side_row`; `scripts/dialog-test.py` (36). Read by eye on public pictures: every disk on one
line, a folder with a name of 60 letters cut in its middle.
