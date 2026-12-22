# 0518 - the filter's bar

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-432 (its keys and places), D-423 (BAR-A)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
ctrl+f stepped through four filters nobody could see the names of. It opens a bar now, over the grid or the picture.

- **The typed line is the only state.** A star does not switch anything on: it writes `rating:>=3` into the line, and
  it is lit because the line has that word. So icons and words cannot disagree, and the old commands (`filter_rated`,
  alt+f) write words too.
- **Typing never empties the list by accident.** On the way to `rating:>=3` the text "rat" is in no file's name, so a
  filter that follows every letter would show nothing, then everything, then three. While a word may still become one
  of the filter's, the list stays as it is. A blank or Enter makes it whole.
- **What the words ask is read off the window's thread**, only what they ask, four files at a time, and applied every
  60 ms: a frame per file would hold the window in a large folder.
- **The picture you were at comes back.** When a filter hides it, the next one stands in; when the filter goes and you
  have not moved, you are at your picture again.
- **The keys:** Enter keeps, Esc puts back what was there, ctrl+f twice shows all. A bar's x is not enough for a
  program that is used with the keyboard.
- The filled star is drawn, not a letter: the icon font has only its outline.

## Found on the way
- The picture came back only when nothing had to be read first: the stand-in was noted when the filter began, before
  the XMP files were there. It is noted where pictures are hidden now. A window check found it, by five presses of
  alt+f.
- A press on x while the line had the keyboard would have kept the filter: the line lost the keyboard in the same
  moment and handed in its text. The first answer of a frame counts.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a filter that hides a picture the moment it is unmarked is what you want under `marked:yes`. **Would
  break if:** an unmark by mistake there; the filter has to go before it can be marked again.
- **Assumed:** a video has no `res:`: its size stands behind mpv, which is not asked.
- **Left out:** what was typed before is not offered again.

## How to verify
`LOOK=bar python -I scripts/look-test.py` (24 checks), `just plugin-test` (its parts SA and FA).
