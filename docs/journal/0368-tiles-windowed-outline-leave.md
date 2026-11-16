# 0368 - A tile is windowed for its lines; the outline outside; the mouse leaves a tile

- **Date:** 2026-11-16
- **Commits:** this entry's commit (the code, the unit tests and the suite parts), the results commit
  after the suite's run
- **Tier:** 2 (T-344 adds a config key; T-341 .. T-343 are fixes)
- **Decisions:** D-334, D-335, D-336
- **Done when:** T-341 .. T-344's rows: unit tests for the windowed decision, the outline's place and
  its timer; `PARTS=tilefs,tileleave just video-test` green, the existing `tiles`, `redraw` and
  `tilechurn` parts still green.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer's round 0363 carried three notes from the owner's H-176 run of a media library organizer's view tiles.

1. **The progress lines were gone in a view tile.** A view tile is a whole blik view drawn into
   one cell of the tiles window, and it shares that window's egui context. So when it asked "is
   the window fullscreen?" it got the tiles window's answer. blik's slideshow line shows only
   when windowed by default (`[view] slideshow_progress = "windowed"`), and so does uosc's thin
   bar (`progress=windowed`); blik also told the view's mpv core the window's state (T-196). In
   a fullscreen tiles window both lines hid. Plain tiles' cores were never told, so their bar
   showed. Now every tile counts as windowed (D-334): the slideshow line asks the host, and a
   tile's core always hears `fullscreen=no`. mpv's own `f` on a tile now toggles the tiles
   window, the same as F11, and the core is told back that it is windowed, on plain and view
   tiles alike. Before, `f` on a plain tile only hid uosc's bar.
2. **The outline covered the lines.** The focused tile's 2 px accent outline was drawn inside
   the cell, exactly over the 2 px progress line at the bottom and over the edges of uosc's title
   and volume. It is now drawn outside the cell, in the 4 px gap between cells, and the tiles'
   area keeps a 2 px margin at the window's edges for it (D-335).
3. **uosc's bars stayed on the tile the mouse left.** blik sent pointer moves only to the tile
   under the pointer, so the tile left behind never heard that the mouse was gone. Real mpv
   gets a MOUSE_LEAVE from its window. blik now sends that same key to the core it left, once
   per leave, when the pointer moves to another tile or out of the window. A single video's
   area does the same.
4. **The owner's ask: the outline's timeout.** `[video] tile_outline_secs` (default 0 = always
   shown, as before) hides the outline after that many seconds without a focus change, a key or
   a pointer move; the next one brings it back (D-336).

## Concepts explained
- **One egui context, many views.** egui keeps per-window input state (pointer, keys,
  fullscreen) in its `Context`. The tiles window's view tiles are full blik views, but they draw
  into child areas of the same window, so they share that one context and its answers. The fix
  checks blik's own `Host` value (Window or Tile) before trusting the context's fullscreen.
- **`StrokeKind::Outside`.** egui draws a rectangle's stroke inside, centred on or outside its
  edge. Outside keeps the stroke off the cell's own pixels.
- **mpv's leave key.** `keypress MOUSE_LEAVE` over libmpv goes the same way as the leave its own
  window would send (mpv's input.c `feed_key` with `force_mouse`): `mouse-pos`'s `hover` turns
  false and every observer hears it. uosc and mpv's OSC hide on that. The next `mouse x y`
  inside the tile enters again by itself (command.c `cmd_mouse`).

## Key files walked
- `crates/blik-core/src/tiles.rs` - `core_fullscreen`: what a tile's core asking for fullscreen
  does (toggle the window once, tell it back).
- `crates/blik/src/main.rs` - the T-196 block now treats a view tile as windowed; the view's
  pointer hand-off sends the leave.
- `crates/blik/src/collage.rs` - `progress_shows` asks the host.
- `crates/blik/src/video_tiles.rs` - `tiles_area` / `OUTLINE` (the margin and the outside
  stroke), `OutlineTimer`, the bare tiles' fullscreen pass, the leave on a move and on
  `PointerGone`.
- `crates/blik/src/video.rs` - `Video::mouse_leave`.
- `crates/blik-core/src/config.rs` - `[video] tile_outline_secs`.
- `scripts/video-test.py` - the `tilefs` and `tileleave` parts.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the H-176 tiles window was fullscreen when the lines were missing (the owner could
  not say; a media library organizer's log count shows cores that heard `fullscreen=yes`). **Would break if:** the
  lines also vanish in a windowed tiles window; then this fix is not the cause and the row
  reopens. **DESIGN bet:** D-334.
- **Assumed:** a 2 px dark margin round the tiles window is acceptable (the owner ruled it).
  **Would break if:** an edge-to-edge look is wanted; then the outline goes back inside on the
  window's edges only. **DESIGN bet:** D-335.
- **Assumed:** uosc's thin bar is 2 px or less at a cell's bottom. **Would break if:** a uosc
  config draws it higher than the cell; the outline is outside the cell either way, so nothing
  of the tile is covered.
- **Assumed:** sending MOUSE_LEAVE to a core the pointer was never in does nothing (blik sends it
  only after a move into that core, `mouse_in`). **Would break if:** a binding on MOUSE_LEAVE in
  a user's input.conf does something unwanted; mpv's own window would run it as well.
- **Assumed:** every egui key, pointer move, button or wheel event keeps the outline. A key that
  goes to a tile's mpv still reaches egui first, so it counts.

## How to verify
- `just test`: `a_tile_core_asking_for_fullscreen_toggles_the_window_and_stays_windowed`,
  `the_focus_outline_stays_in_the_window_and_off_every_other_cell`,
  `the_outline_hides_after_its_seconds_and_returns_on_a_focus_change_a_key_or_the_pointer`,
  the config test's `tile_outline_secs` cases.
- `PARTS=tilefs,tileleave just video-test` (the results are under Measured once run).
- The owner's hand check is a media library organizer's H-177.

## Measured
On testpc through the fleet (T-239, D-294), the release build of b9ed17b and 2164ca0:
- `PARTS=tilefs,tileleave,tiles,redraw,tilechurn`: 45 of 46. The one FAIL was the new check
  itself: it asked for 0 accent pixels in the focused cell's bottom 2 rows at a 40-level
  tolerance and found 2 of 2546, the photo's own blue, while the line (60 magenta pixels) and the
  outline under the cell (2546 accent) were right. The bar is now under a tenth of a row at a
  12-level tolerance (2164ca0); an outline inside the cell fills both rows and still fails it.
  `tiles`, `redraw` and `tilechurn` stay green.
- `PARTS=tilefs,tileleave` again: 9 of 9 (tilefs 1 s, tileleave 2 s of part time).
- The same two parts on the installed 0.6.111: 2 of 9. Every new check FAILs there: in a
  fullscreen tiles window the view tile's core read `fullscreen` true; the slideshow line had 0
  magenta pixels and the cell's bottom rows 2552 accent ones (the outline inside, over the line);
  `f` toggled no window; tile 1's core still hovered after the pointer moved to tile 2 and out of
  the window; no outline line (the key does not exist there). So the checks catch the defects
  they are for.
- The 0.6.112 package (d86b12b, sha256 77e2185f...; its binary 2881df8d..., equal to /usr/bin/blik
  after the owner's install): `just installed-test` on testpc green, video 433/433 (265 s), collage
  58/58 + 1/1, dialog 32/32, chrome 51/51; 320 s of the 437 s budget.
- The owner, 2026-11-16: "h156 done and a media library organizer h-177 is success" (a media library organizer's H-177: two video tiles and a
  picture tile, the mouse from tile to tile, both lines windowed and fullscreen, f, the outline's
  timeout). v0.6.112 TAGGED on d86b12b.
- a media library organizer's info handoff of 2026-11-16 (round 0363): H-177 passed ("new blik installed and h-177
  works", `pacman -Q blik` 0.6.112-1). The key's name reached a media library organizer after H-177's chat, so whether
  the owner set `tile_outline_secs` in H-177 is not known: the timeout's proof is `tileleave`'s
  headless check (1 s) and the timer's unit test, not the owner's eyes.

## GUI KB feedback
- Lesson added (gui_lessons_learned 8a8c9c9, lessons/egui.md "A view drawn inside another
  window's cell reads that window's state: ask your own host").
- `make citations` there fails on two citations older than that commit: lessons/egui.md:28 and
  research/02-unda-gui.md:48 cite `[unda vendor/eframe/UNDA-PATCH.md:1]`, a file unda no longer
  has (unda left its vendored eframe; cite the commit that held it, e.g. `[unda fa34a98]`, or the
  path at that commit). Not fixed from here.
