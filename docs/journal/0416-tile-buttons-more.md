# 0416 - a media library organizer's buttons: seek, the big place, close every tile, a more menu, a bar that hides

- **Date:** 2026-11-25
- **Commits:** one per row, under "Commits by row" below
- **Tier:** 2
- **Decisions:** D-371 (the bar hides), D-372 (three tile buttons), D-373 (tile-video /
  tile-picture, 12 per place), D-374 (the more menu), D-375 (close every tile); DESIGN 40
- **Done when:** the rows' own lines (TASKS T-387 .. T-391): each part's checks in
  `PARTS=tilectl,tilebuttons,tilebar` on testpc, the unit tests, the owner's h171 scripts

> Plain English for an owner who does not read Rust fluently.

## What + why
T-368 asked a media library organizer which actions it would want as buttons on the tiles window. a media library organizer answered
with 12 (round 0369), and the owner approved all 12 in a media library organizer. Nine of them a media library organizer draws itself
through `button_add`: blik only had to say where they may go. The other three are blik's own.
The owner ruled blik's side in two modal batches the same day:
- blik's three: seek back / forward and the big place in a tile's row, and close every tile on
  the bar, which asks first unless a setting says not to;
- two protocol changes for a media library organizer's: a tile button for video tiles only or picture tiles only,
  and 12 buttons per place instead of 8;
- no rank for a controller's buttons ("blik buttons first, a media library organizer keys don't have priority"), so
  whatever does not fit a row or the bar goes into a more menu;
- the tiles bar hides 3 s after the pointer leaves it, drawn over the tiles so nothing
  reshapes, and comes back when the pointer reaches the window's edge.

## Commits by row
- **T-389** (D-373): `button_add` takes PLACE `tile-video` / `tile-picture`. A button kept
  with one of them is drawn only while its tile shows that kind. The test is the one the tile
  row already used for its own sound button: a plain tile is a video (its core plays it), a view
  tile is a video while its view shows one, so a view tile with a mixed list changes its row as it
  moves. A place now holds 12 buttons per list.
- **T-387** (D-372): a video tile's row gains back (rewind) and forward (fast-forward), and a
  tile beside another gains the big place (number-square-one; arrows-out-simple was already
  the bar's grow). Back and forward hand the tile's core its own `LEFT` / `RIGHT` key, the way
  a key on the focused tile does, so they seek mpv's 5 s, or whatever the user's input.conf binds
  there. a media library organizer asked for 10 s; the button follows the key instead, so the two can never differ.
  The big place runs alt+b's command on the clicked tile.
- **T-390** (D-374): the more menu. A tile row used to drop buttons from the left (a media library organizer's first)
  when the tile was too narrow, and the dropped ones had no mouse way at all. Now the row puts a
  more button (three dots) first, gives blik's own buttons the room next, then a media library organizer's in the
  order a media library organizer added them, and lists everything else; a click on the more button opens the list
  below it, a click on a line runs that button. The bar does the same at its far end, its list
  opening above a bottom bar. Esc, a press outside the list or the more button again closes it.
  On the way: a view tile (a whole blik view in a cell) is drawn before the row, and its video
  forwards every press inside its area to its mpv, so by the code a press on a view tile's row
  reached its mpv as well. Read in the code, not seen in a run (UNVERIFIED). The presses over the
  row and over an open list are now taken out of the input while the views draw, as the reorder
  mode does for every press (T-384).
- **T-388** (D-375): close every tile, a bar button (x-square) and alt+q. With `[video]
  tiles_close_all_confirm = true`, the default the owner asked for, the first press only asks on
  the status plate and lights the button; alt+q or the button again closes every tile, and any
  other key or a press anywhere else keeps them. On a narrow bar, where the button sits in the
  more list, the more button and the list count as the button. The tiles close one by one as q
  closes them, so the last close does what q on the last tile does: `--tiles` (a media library organizer's window)
  quits, a window opened by shift+w goes back to the viewer.
- **A build fix on the way:** T-389 made the row code read `ButtonPlace` from blik-core's socket
  module, which only a build with `ipc` has; a `video` build without `ipc` stopped compiling,
  the exact break D-366 put `just clippy-features` in the release for. The type now lives in
  blik-core's `tiles` module, and the socket code re-exports it. It never reached a package.
- **The question that faded (found by the owner's h171, 0.6.128 never tagged):** blik's status
  plate lets an information line fade after 5 seconds, and the close-all question was such a
  line. The question vanished while blik still waited for its answer, so a later click closed
  every tile with nothing asking. The question now stays on the plate until it is answered, the
  way an alert stays until the next command (POSTMORTEM 2026-11-25).
- **T-391** (D-371): the bar hides. With `[video] tiles_bar_hide_secs = 3`, the new default, the
  tiles take the whole window and the bar is drawn over their bottom edge. It shows at the open,
  while the pointer is in its 36 px at the edge, while its more list or the close-all question is
  open, and goes 3 seconds after the last of those; going is one repaint asked for that moment, not
  a frame every refresh. The tiles never change shape for it, so no video is cut or rescaled when
  it comes and goes. Presses over the shown bar are kept from the tiles under it the same way as
  the row's. The status plate stays where it was, above the strip, so it never jumps. 0 brings
  back the strip of its own, always shown. The cost, accepted by the owner: while it shows, a
  bottom bar covers the bottom row's uosc timeline; `tiles_bar = "top"` or 0 avoids it.

## Concepts explained
- **A popup in its own layer.** The list is an `egui::Area` on the foreground layer, so it draws
  over the tiles and wins the clicks over them; its rect is kept between frames, because the view
  tiles are drawn before it and must know where it was.
- **Taking presses out for a while.** egui hands each frame's events to everything drawn that
  frame. `take_presses_in` moves the presses over the row and the list out of that list while the
  view tiles draw and puts them back after, so the row's own buttons still get them.
- **One test for "shows a video".** The row's own buttons and the controller's now ask the same
  helper (`App::tile_shows_video`), so blik's sound button and a media library organizer's marker can never disagree
  about what a tile shows.

## Key files walked
- `crates/blik-core/src/ipc.rs` - `ButtonPlace` (`name`, `in_tile`), `MAX_BUTTONS` - the
  protocol's words and the rule for which tile draws a button.
- `crates/blik/src/video_tiles/ctl.rs` - `Ctl`, `App::tile_ctls`, `App::tile_shows_video` -
  the controller's buttons for one tile's row.
- `crates/blik/src/video_tiles/more.rs` - `draw`, `bar_fit` - the list and the bar's fit.
- `crates/blik/src/video_tiles/buttons.rs` - `fitted`, `App::tile_row` - the row's fit, its more
  button and list.

## Assumptions + risks
- **Assumed:** the user's `LEFT` / `RIGHT` in a tile's core still seek. **Would break if:** an
  input.conf binds them to something else; the buttons then do that, as the keys do. **DESIGN
  bet:** D-372.
- **Assumed:** a plain tile always shows a video. **Would break if:** a media library organizer starts plain tiles
  on pictures through mpv (its picture tiles are view tiles today); a `tile-picture` button
  would then never show there. **DESIGN bet:** D-373.

- **Assumed:** a list's rect from the last frame covers this frame's presses. **Would break if:**
  the list moves between two frames under a press (it moves only with its row, which does not
  move while the pointer is on it). **DESIGN bet:** D-374.

- **Assumed:** the pointer reaching the window's edge is the way to find a hidden bar. **Would
  break if:** a touch screen or a pointer that never moves (keys only): the bar's keys still work
  with it hidden. **DESIGN bet:** D-371.

## Results (2026-11-25, testpc, the dev build with the package's features)
- `PARTS=tilectl,tilebuttons,tilebar,tilereorder,tiles,tilesettings,progressbar`: 89 of 90 in 66 s.
  The one FAIL was the test's own: it waited for the reorder mode's `tiles order 2,1` after
  the big button, which runs alt+b's swap and prints `tile 2 to place 1 (tile 1 to place 2)`
  (6b7abd9); tilebuttons again: 15 of 15.
- `just clippy-features` found a `video` build without `ipc` no longer compiling (T-389's import),
  fixed in 883259d before any package.
- The h171 replay (`ROUTES=h171`): 34 of 34, both scripts' routes and a minimal route each.
- The 0.6.128 package on testpc (installed-test's pick since v0.6.127): chrome 118, dialog 32,
  ipc 266, compare 78, collage 60 + 1, video 506 of 507 in 301 s of its 309 s budget. The one
  FAIL was the new hide check reading the tile's rect before sway had sized the window (before
  (2,41,1276,718), kept and after (444,2,2552,1436)); it now waits for the workspace's size
  (b333437), tilebar on the package 15 of 15. The h171 replay on the package 34 of 34.
- The owner's H-171 on the 0.6.128 package (2026-11-25): h171-tilebuttons every CHECK ok and
  "y" (the list showed each hidden button with its icon and name); h171-bar run 1 FAILed step 4
  (Esc kept the tiles: 0): the question faded after the plate's 5 s and the next click closed
  both tiles unasked (POSTMORTEM 2026-11-25); run 2 every CHECK ok and "y" (the question
  readable above the bar). Fixed in c84fc39; 0.6.128 never tagged; the fix ships in 0.6.129.
- Placing it on testpc showed a second, test-only race: with the bar hidden by default, a bar
  hidden while sway sized the window kept its first size's `tiles bar NAME at` lines, and a
  click read from them missed the bar. The tests now read the bar at the window's present size
  (c92cb0c). `--verbose` prints `blik: status line sticky|fades: TEXT` as the plate takes a line.
- The owner's H-172 on the 0.6.129 package (2026-11-25, /usr/bin/blik its binary by sha256):
  every CHECK ok; the question stayed on the plate 16 s, Esc kept the tiles, a click closed them.

## How to verify
- The owner's H-171 scripts, each start and a minimal route replayed headless: `ROUTES=h171 python -I
  scripts/route-replay.py` (route_h171_buttons: three view tiles, `add.py`'s 12 buttons, the window
  floated to 1100 x 700, forward / back / more / a list line / big; route_h171_bar: away, edge, the
  close-all click, Esc, alt+q and the closing click);
- `cargo test -p blik-core --lib button_add` (the places and their rule);
- `PARTS=tilectl just video-test` (a tile-video button in the video tile's row only, a
  tile-picture one in the picture view tile's only, the thirteenth bar button refused);
- `PARTS=tilebuttons just video-test` (the rows' names, forward / back move `time-pos` by 5 s,
  big gives `tile 2 to place 1`; at 1100x700 with 12 controller buttons the more button, the
  hidden list in add order, a click on a list line sending its message on the tile's socket);
- `PARTS=tilebar just video-test` (at 700x600 with 12 bar buttons the bar's more button, its
  list, a line's message on the window's socket; close all asked, Esc keeping both tiles, two
  clicks closing them and the window quitting, one click with the confirm off; at the default
  `tiles_bar_hide_secs = 3` the tile under the bar, `tiles bar away` 2.5 .. 4.5 s after the
  pointer leaves, `shown` at the bottom edge, the tile's rect unchanged).
