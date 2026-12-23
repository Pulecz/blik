# 0544 - The window's long functions cut (T-532, D-445)

- **Date:** 2026-12-23
- **Commits:** the picture page; then the frame, the commands, the start, the tiles, the video, each its own
- **Tier:** 2
- **Decisions:** D-445

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
**The picture page.** `content` painted everything you see in the viewer: 1,110 lines, one after another. It is now a list of
steps in the order they are painted, about 100 lines, and each step is a function: the wheel, the clicks, the picture up onto
the graphics card, the picture drawn, the info panel, the lines at the bottom. The steps lie in three files:
`picture_view.rs` (the page and what the mouse does), `picture_paint.rs` (from a decoded picture to the screen),
`picture_over.rs` (what stands over it).

The old function kept about forty local values alive from top to bottom. Two small structs carry what the steps share now:
`Area` says where this frame paints, `Now` says which picture it found and what of it is decoded. A step that wants neither
does not get them, so its signature says what it depends on.

**An idiom: borrowing.** Rust lets one function change the window's state only while nobody else reads it. In one long
function the compiler sees every line and sorts that out alone. Across functions a value read before and used after a change
must be copied or handed over. That is why the picture's decode is held as a counted handle (`Arc`): copying it copies a
pointer, not the pixels.

**One frame.** `frame_ui` runs sixty times a second while something moves: 735 lines, now 88 that name the order. What came in
since the last frame, the keys, the slideshow, then the picture with its bars and the dialogs over it. A dozen things can own
the keyboard (a prompt, the crop, the help ...); each is a small function that takes its keys and says whether it was up.
`owners_take` asks them in the old order.

**The commands.** `execute` is a list with one line a command. The compiler still refuses a command without a line.

**The window's start.** `App::build` was 579 lines, a hundred of them copying one setting each into a local name. The settings
stand in the list of the fields now. It stays the longest function in the program at 432 lines, on purpose: it is a list of 323
fields, and Rust refuses to build when one is forgotten. Cutting it would take that check away.

**The command line.** `main` was 877 lines and is 97. `app/flags.rs` reads the flags and refuses the pairs that do not go
together; `app/launch.rs` finds the list, the socket and the renderer. Proof: 3,279 command lines, wrong ones and right ones,
given to the old program and the new one without a screen: the same words, the same exit codes, the same files written.

**The tiles.** `tiles_content` (514 lines) and `tiles_frame` (246) are three files now, one question each: `tiles_frame.rs`,
what the players do before anything is painted; `tiles_draw.rs`, what is painted over the videos and in which order;
`tiles_mouse.rs`, whose click it is. `video_tiles.rs` went from 2,634 lines to 1,866.

**The video page and the cull self-test.** `video_frame` names its eight steps: refuse a bad EDL, start the player, follow it
when it went elsewhere, load the shown file, follow its fullscreen, draw, go on at the end, say the hints once.
`--selftest-cull` is a small struct with one function a test. Old and new program print the same 50 lines on a fresh sandbox.

**Where it stands.** Lines in functions over 100 lines, of all function lines: 25.3 % at 0.6.154, 14.4 % now. Over 200 lines:
25 functions then, 11 now: the window's start (above) and ten in files this task did not touch (T-533).

## Decision ledger
- **Assumed:** the order of the steps is the order of the old lines. The headless suites read the screen back pixel by pixel
  (look 230 checks, ipc 287, plugin 174), so a step painted too early or too late would show.
- **Would break it:** a new step put in the middle without looking at what the later ones read. The list in `content` is
  where to look first.
- **Not done:** a crate that parses flags. The help text, mpv's spellings (`--name=value`) and the subcommands are blik's own;
  a dependency would have to be bent to them (rule 20).
