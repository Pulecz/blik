# 0516 - the tree starts at your places, and its rows say more

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-420 (three starts, target numbers, `count_below`)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The tree began at /, so 17 of its 30 rows were the system's folders and the pictures came three steps in.

- **`[tree] start = "places"`** (default): the smallest place that holds the open folder is open at the top: the pictures
  folder, home, a disk, or the computer. Every other place is one row below a line. `"root"` is the one tree from / as
  before, with the new rows. `"folder"` lists only the open folder's neighbours; the line above goes up, `l` goes in, and the
  set targets are rows at the bottom.
- **One folder can have two rows**: the pictures folder is a place and lies in home too. So what is open and where the cursor
  is are kept by place and path; what a folder holds is still read once.
- **Nothing moves under the pointer.** A folder opened from its row stays where it is. Only a folder that no row shows (ctrl+o,
  the recent list) brings its place to the top and closes the others to one row.
- **Rows**: 24 px, an arrow only where a branch can open, a disk's icon, the count only where there is one, a target's digits
  on its folder. The header has the open folder's name, how many pictures and where; the targets line is gone.
- **`[tree] count_below`** (off): a closed folder without pictures says "128 below". One walk at a time on one of the two
  counting threads, so the rows on screen never wait for it; it stops when its row is gone, and enters no mount and no
  dot-folder.

## Found on the way
- The count beside a folder counted still pictures only. A folder of videos said 0 and would now say nothing. It counts what
  opening the folder lists: videos, comic books, RAWs, a RAW beside its JPEG once.
- The Open dialog and the tree each had their own reading of the mount table. `places.rs` is the one list for both.
- A hidden tree read the folders above every folder you opened. It reads nothing until it shows.
- Under `"folder"` a drag over a row does not go into it by itself: every row under the pointer would become another
  folder in the middle of a move.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the pictures folder is `~/Pictures`. **Would break if:** the system's language names it otherwise; home still
  holds it, one step in.
- **Assumed:** a disk the user cares about is mounted under /mnt, /media, /run/media or in home. **Would break if:** it is
  at /data; then "Computer" opens for it.
- **Accepted:** a disk's own row has no count and always an arrow: asking a dead network disk hangs a thread for minutes.
- **Not known:** how long `count_below` takes on the owner's network disk. It is off, and the manual says that it is slow there.

## How to verify
`cargo test -p blik-core --lib -- tree places counts`; `LOOK=tree,menus python -I scripts/look-test.py`.
