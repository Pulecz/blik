# 0481 - shots of the grid with the tree, a menu, crop, convert (T-499, T-500)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-418
- **Done when:** every new shot is taken at 1280x720 and 3440x1440, and none shows a folder or a disk of this machine.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Canvas rounds 4 and 5 start from today's screen, and the shot set had none of the grid with the folder
tree, an open menu, the tree's right-click menu, crop, the format chooser or a filled recent list.

A tree starts at `/`, so a shot of it lists the machine's own folders, and the Open dialog lists its
disks. The library shots therefore run blik in a mount namespace (bwrap): the system's folders read-only,
this repo, and a photo library made from the CC0 crops on `/mnt/nas`; everything else of `/` is empty.
`/run` stays empty too: the disks mounted under `/run/media` had shown in the Open dialog.

Seen while taking them, both on round 5's boards: crop pressed before the full decode only says to wait
and drops the key, though the picture is on screen; the format chooser says its line twice.

## Key files walked
- `scripts/ui-shots.py` (`make_library`, `in_library`, `shots`, `take`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik under bwrap draws as outside it (same GPU, same fonts). **Would break if:** a
  distribution keeps libraries outside /usr and /opt.

## How to verify
`SIZES=1280x720 python -I scripts/ui-shots.py grid-tree-full tree-menu recent open-dialog info-full`.
