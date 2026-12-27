# 0571 - the bar at its edge, and a line on videos

- **Date:** 2026-12-27
- **Commits:** the commits of T-606, T-607 and T-608, on the branch `next`
- **Tier:** 2
- **Tasks:** T-606, T-607, T-608
- **Decisions:** D-502 to D-505 (DESIGN 57)
- **Done when:** the three rows' lines; the owner looks at it with 0.8.0's package

## What + why
The owner said yes to the drawings and named two faults of the tiles window.

**The bar came at every move of the mouse** (T-606). Since 0.6.140 the bar waits while a tile's own buttons show, so that
the tiles do not grow under a click (D-398). The code asked one question, "is there a reason for the bar", and used the
answer twice: to keep it and to open it. A tile's buttons show at every move, so every move opened the bar. There are two
questions now. Its edge, its list and the close-all question open it; a pointer on a tile's buttons, or a button held down,
only keeps one that is there. So it goes 3 s after the pointer left it, whatever the mouse does over the tiles.

**No line on videos** (T-607). uosc drew the thin line of a video at rest, blik draws one for a picture's slideshow. When
blik's own controls took uosc's place nobody missed the line, and no test asked for it: `progressbar` looks at uosc's. blik
draws it now, in the look of the picture's, wherever a video's strip is hidden.

**The bar at another edge** (T-608). `tiles_bar = "top"` has been there since 0.6.124, and only the bottom was ever tried
with a bar that hides. At the top a tile's buttons stand inside the bar's 36 points, so going for a button opened the bar
and pushed the button away. There the bar waits two frames to see whether the pointer stands on a tile's button. Five
commands move it while blik runs.

## Concepts explained
- **Latching:** `bar_held_at` is a time, not a yes or no. Everything that keeps the bar sets it to now, and the bar shows
  while that time is young. Such a value forgets why it was set, so what may only prolong has to look first whether there
  is something to prolong (`t.bar_shown && works`).
- **Immediate mode:** each frame asks where the pointer is and draws from the start. What stands under the pointer in this
  frame is known only after it is drawn, so the bar asks for the places of the frame before.

## Key files walked
- `crates/blik/src/video_tiles.rs` - `tiles_bar_shows` - what opens and what holds; `bar_moved`.
- `crates/blik/src/palette_ui.rs` - `tiles_bar_to` - the place for this session.
- `crates/blik/src/app/video_view.rs` - `video_line`; `video_tiles/tiles_draw.rs` - `tile_lines` - the line, alone and in
  tiles; `video/player.rs` - `share_done`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a tile's buttons are drawn within two frames after the pointer comes. **Would break if:** the row waits
  longer (the icon font at the very start); then a bar at the top opens under a pointer that goes for a button. **DESIGN
  bet:** D-505.
- **Assumed:** a video's frames wake the window often enough for its line. **Would break if:** a video has a picture every
  ten seconds; then the line moves with the pictures.

## How to verify
`PARTS=baredge,videoline,tilebar,rowclick python -I scripts/video-test.py`

## GUI KB feedback
What keeps a panel open must not be what opens it: two questions, two conditions, and a test that moves the mouse where
nothing should happen.
