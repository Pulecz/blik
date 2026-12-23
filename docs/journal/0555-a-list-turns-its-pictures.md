# 0555 - A list says how its pictures are shown

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-553
- **Decisions:** D-453 (DESIGN 48)

## What + why
The media library organizer lets its user turn a picture without touching the file, and asked that blik shows it so. A line
`#BLIK-VIEW turn=90 mirror=1` in a list now does that for the next picture, alone, in the grid, a collage, a compare and a
view tile. `blik --playlist=FILE` is new: the organizer's request named it, and blik had `loadlist` on the socket only.

## Concepts explained
- **One place instead of five.** The turn sits in the item's `Source` (`Source::Turned`, a wrapper around a file or an address)
  and is put on by the two functions that decode, `decode_entry` for the view and `decode_thumb` for the grid. Everything that
  draws gets a picture that is turned already, so nothing else had to learn it. The exception is the grid with rows, which
  reads a file's size before it is decoded: it swaps width and height itself.
- **Turned, then fitted.** A decoder makes a picture as large as its room. For a quarter turn the room is turned first, or the
  picture would come out too small.
- **A write takes the turn over.** After alt+r the file holds what was seen, so the item must lose its turn, or it would be
  turned twice. `Turns` keeps what a write took, per item, for `u` and `U`.

## Decision ledger
- **Assumed:** the list's maker makes a new list after blik wrote a file. blik cannot tell it.
- **Risk:** the same file twice in one list with two turns: a write to one leaves the other item's turn on the new file.
- **Rejected:** a wrong line counted as a comment. The picture would be shown the wrong way round, and nobody would know why.
- **Rejected:** turns in a plain tile. libmpv adds its own rotation to the EXIF one, and with a mirror between them the sum is
  wrong for a photo taken upright; blik says that the tile does not turn. The organizer opens every list with a picture as a
  view tile.
- **Left as it was:** a copy in another size or format is made of the file as it is, as with `r`.

## How to verify
`IPC=turned python -I scripts/ipc-test.py`: 31 checks in 8 seconds. The test picture has a colour in each corner, and the
corners are read off the screen, in each of the five places, for all eight positions. Then alt+r, `u`, `U`, `u`, each on the
screen and in the file.
