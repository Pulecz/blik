# 0505 - one list for the formats, the recent folders and the apps

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-427 (built, its convert, rename and recent part)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Three small boxes each drew their own list: the export formats (alt+x) as one line of text, the recent folders as
monospace paths, "Open with..." as buttons. T-509 gives them one (`list_box.rs`): a key at the left, the name, dim words
after it, a word at the right. A click works on every line now, also on a format, which had only its letter.

**The formats** said their line twice: in the box and on the status line under it. The status line's copy is gone. The
box's last line says how many pictures go where, read from `[batch] export_dir`.

**F2** wrote old and new name on one line, and a long name pushed "Enter renames" out of the window. Now the old name
stands over the new one, what is new in it is lit, and the keys have their place first: the names are cut to what is left.
The lit part is found by looking for the old name inside the new one; when a pattern drops the old name, what both begin
and end with stays plain.

**The recent folders** start with the folder's own name, its place after it from the disk's name on ("nas / Pictures /
2026"). A digit opens its line at once. A folder that is gone says "not there now", and its digit does nothing.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a disk is what is mounted under /mnt, /media or /run/media. **Would break if:** one is mounted elsewhere;
  its place then starts at the root, which is longer and still right.
- **Assumed:** looking at 12 recent folders when the list opens is quick. **Would break if:** one is on a dead network
  mount; that wait was there before and is not made longer.

## How to verify
`LOOK=lists python -I scripts/look-test.py` (the files each line writes, the plate's colours, a name of 170 letters).
