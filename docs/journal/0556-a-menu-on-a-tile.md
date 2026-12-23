# 0556 - A menu on a tile

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Tasks:** T-552
- **Decisions:** D-454 (DESIGN 49)

## What + why
The media library organizer's user wants to press a button on a tile, type a tag and get a new tile with its files. The
organizer has the tags, blik has the window. `menu_open ID TITLE FILE` on the tile's socket opens a list with a search
line on that tile, and one event says what was picked.

## Concepts explained
- **One menu a window, kept by the window.** A view tile is a whole blik with a socket of its own, but it cannot see
  what the window shows over it. So it only reads the file and answers; the window takes the menu, draws it and sends the
  event back through that tile's socket. A plain tile's command goes the same way.
- **5,000 lines, 20 drawn.** `list_box` made a widget for each line. It now makes room for all of them and draws those in
  sight. The other boxes that use it got this too.
- **The box does not move while you type.** Its list is as high as all lines want, not as those the search leaves.
- **Two passes for the first frame.** The list may take what the title, the search line and the last line leave of the
  tile, and egui knows their height only after it laid them out. The first pass measures and is thrown away.

## Decision ledger
- **Assumed:** a controller's IDs begin with its own word and a dash (`ctl-tag`). An ID without a dash is answered with
  itself as NAME.
- **Risk:** the controller's program can take the keyboard at any time. It could already do that with `keybind`.
- **Rejected:** refusing a menu that cannot be shown now. A view tile's socket cannot know, and two kinds of answer for
  one thing would each need their own code at the other end.
- **Said back to the organizer:** TITLE has a limit of 80 characters, which its request did not name.

## How to verify
`IPC=menu python -I scripts/ipc-test.py`: 30 checks in 19 seconds, one for each sentence of DESIGN 49.
