# 0506 - the Open dialog shows the picture

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-427 (built, its Open part)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
ctrl+o listed names only: "P1260412.jpg" says nothing. T-510 puts the highlighted picture at the right, with its name,
size and date, and the last three folders you had open at the side, above "Folders".

**The list never waits.** The picture comes from two workers of the dialog's own, the lines under it from one thread at a
time. A step to another file replaces what is asked for, so a file passed by quickly is never read. The grid's own
workers could not be lent: the grid behind the dialog asks them for its cells in every frame, and the two would take turns
throwing the other's wish away.

**The workers stay** when the dialog closes, only their pictures go. Ending a worker means waiting for the file it is on,
and a network disk that does not answer would then hold the window.

**The recent folders are not looked at** before they are listed, as nothing at that side is (T-312). One that is gone
says so when it is clicked.

The preview is there in a window at least 900 points wide; below that the list needs the room. A file that is no
picture, video or book is named, never opened.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** two workers are enough. **Would break if:** two highlighted files sit on a dead mount; the previews then
  stop until it answers, the list does not.
- **Known, not fixed:** "Selected file: NAME" at the bottom is dark blue on dark grey. The picker's library paints that
  one word with the colour of a selected row, and has no setting for it. It is one line in that library (rule 34).

## How to verify
`just dialog-test`: the preview's place, colour, size and date; a picture of 40 megapixels still being read while the next
one is already shown; the recent folder at the side.
