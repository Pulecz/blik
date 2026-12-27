# 0574 - out of sight, and the repeat

- **Date:** 2026-12-27
- **Commits:** the commit of T-609 and T-610, on the branch `next`
- **Tier:** 2
- **Tasks:** T-609, T-610
- **Decisions:** D-506, D-507 (DESIGN 58)
- **Done when:** their lines in TASKS.md

## What + why
The media library organizer counts how long a picture or a video was watched. Since 0.8.0 blik can hide tiles by the zoom. For a
video the organizer sees the pause; a hidden picture went on counting, since nothing said that it was hidden. blik's letter of
the same day had claimed that it gathers no time, which is wrong for the organizer's default. `blik-tile-held` on a tile's own
socket says it now.

The second gap: "loop this file" in blik's menu sets the video's repeat. A view tile's socket answered `loop-file` with blik's
own hold on the slideshow only, so the organizer's repeat button stayed dark. Over a video the socket now says the video's.

The organizer asked for "on when either is on". That was not built: it sets both when its button is pressed, so after the user
turned the repeat off in the menu the hold would have kept the button lit.

The same day the version went to 0.8.1 on `next`, for one Arch package on the owner's PC, as 0.8.0 (D-496): no tag, nothing
public. Nothing changes on blik's own screen, so the owner has no script to run; they see it in the organizer.

## Concepts explained
- **A fact with one source:** "is this tile drawn" was worked out inside the drawing. The socket needed the same answer, so it
  became a function, and the drawing asks it too. Two copies would part ways with the next rule.
- **An event that waits for a frame:** the window draws only when something wakes it. A view tile is told that it is hidden in
  the middle of a frame, after its socket was served, so the event goes out with the next one. The change asks for that frame.
  A build without this line passed the same test: the zoom and the fill wake the window again by themselves. It is
  a guard.
- **Who refuses:** a line blik does not know goes on to the tile's mpv. A property that blik knows and nobody may set went there
  too, and mpv answered "not found". blik refuses it itself now, on every socket, for all such names.

## Key files walked
- `crates/blik-core/src/ipc.rs` - `Prop::TileHeld` - the name, and that nobody may set it.
- `crates/blik/src/video_tiles.rs` - `out_of_sight`, `tile_held` - the one answer.
- `crates/blik/src/video_tiles/tiles_frame.rs` - `views_frame` - tells each view tile, and asks for the next frame.
- `crates/blik/src/ipc.rs` - `prop_read`, `prop_ask`, `own_value` - `loop-file` goes the way `pause` goes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** "out of sight" is what a controller wants to know, also when the hidden tile plays on (`tile_fill = "play"`).
  **Would break if:** one counts the sound of a hidden video as watched. **DESIGN bet:** D-506.
- **Assumed:** a controller that sets the repeat sets the video's too. **Would break if:** one sets only `loop-file` over a
  video and waits to read it back. **DESIGN bet:** D-507.

## How to verify
`PARTS=tilezoom,single python -I scripts/video-test.py`
