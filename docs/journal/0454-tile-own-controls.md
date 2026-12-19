# 0454 - A video tile's own controls: blik's timeline and volume, or uosc's line

- **Date:** 2026-12-19
- **Commits:** `029c731` (the blik side), `d5313e1` (uosc's line), `4512848` + `8db6865`
  (the t369 part), `9bbeb9b` (the measures' bench), `47b3c3a` (h183's route), this commit
  (H-183's look)
- **Tier:** 2
- **Decisions:** D-394 (T-369's rulings), D-395 (the pick after H-183),
  D-396 (blik's controls chosen on B-98), DESIGN 40.10
- **Done when:** T-369's: both UIs on the same clips, measured (a click to its effect, CPU,
  dropped frames at 4 and 16 tiles) and shown side by side to the owner; the owner picks one, the
  other UI leaves video tiles. This entry's first part: `[video] tile_ui = "blik"` starts bare
  cores and draws the strip; unit tests for the time and volume under the pointer.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner asked on 2026-11-24 for a video tile with an empty libmpv, every control blik's, set
against the same buttons modelled in uosc, to see which is better and faster. D-394 ruled the
shape on 2026-12-19: blik's side is its button row (T-366), a timeline along the bottom in the
picture slideshow line's look and a volume, no thumbnail preview; uosc's side gets blik's buttons
in its own `controls` line.

This commit builds the blik side behind a new key, `[video] tile_ui`. With "blik" a tile's mpv
core starts with no on-screen controller and no scripts, so uosc and thumbfast never load in it,
and blik draws a strip along the tile's bottom while the tile's buttons show: a line filled as
far as the video has played, and a volume line at its right. A press or a drag on the line seeks,
on the volume sets it; the wheel steps the volume. "uosc" stays the default until the owner
picks.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **An immediate-mode widget made by hand.** egui redraws the whole window each frame and asks
  each widget again whether the pointer is on it. `ui.interact(rect, id, Sense::click_and_drag())`
  claims a rectangle for one frame and returns what the pointer did there; the strip makes two of
  these (the line, the volume) only in frames where it shows. egui gives a press to the last
  widget made under the pointer, so the strip, made after the tile's own click sense, takes the
  press before the tile's double click (fill) sees it.
- **Disjoint field borrows.** `tile_timeline` holds a shared borrow of one tile's mpv core while it
  writes other fields of the same tiles state (`focus`, `line_sent`). Rust allows that when the
  code names the fields directly (`t.focus = i`): the borrow checker tracks each field apart.
- **One press, one seek per place.** A held press reports its place every frame; sending a seek
  every frame while the pointer stands still would queue identical seeks. The strip keeps the tile
  and the x it last sent (`line_sent`) and sends again only when the x changes.

## Key files walked
- `crates/blik-core/src/config.rs` - `TileUi`, `video_tile_ui`: the key, strict (a stray word
  warns and keeps "uosc"), its template lines in `default-config.toml`.
- `crates/blik/src/video.rs` - `Role::BareTile`: `osc=no` and `load-scripts=no` before the start,
  `osc` off again after the mpv.conf and the profile, the profile's scripts not loaded
  (`apply_profile`'s `scripts`); a `volume` observe (`Video::volume`) beside `time-pos` and
  `duration`.
- `crates/blik/src/video_tiles/timeline.rs` - `layout`, `time_at`, `volume_at`,
  `volume_stepped`, the labels (pure, tested), and `App::tile_timeline`: when the strip shows, the
  presses, the wheel, the drawing and the `--verbose` lines.
- `crates/blik/src/video_tiles.rs` - the strip drawn after the row; its rect joins the rects
  whose presses and wheel never reach a tile's mpv.
- `crates/blik/src/collage.rs` - `progress_line`: the slideshow line's track and fill, now one
  function both draw with; the track's colour moved to `style::PROGRESS_TRACK` (T-470's
  collage.rs item: a colour built from a named alpha outside style.rs, which the look scan missed).
- `crates/blik/src/video_tiles/buttons.rs` - the row sits 8 pt from the edge on a bare tile: no
  uosc volume column to clear (a view tile's video keeps it: its view's core loads the folder's
  scripts).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv unloads its own osc when `osc` is set off after the start, so a folder's
  mpv.conf with `osc=yes` leaves a bare tile bare. **Would break if:** mpv loaded the osc once at
  the start only; the video-test part `t369` checks the bare core shows no osc.
  **DESIGN bet:** D-394.
- **Assumed:** `load-scripts=no` keeps every script from the folder's scripts/ out. **Would break
  if:** the folder's mpv.conf names scripts with `scripts=`; that is the stated limit (DESIGN
  40.10).
- **Assumed:** the strip hides with the row, 2 s after the last move, as uosc's bar hides.
  **Would break if:** the owner wants the line always shown; then it is one condition in
  `tile_timeline`.

## The uosc side (uosc's controls line)
With `tile_ui = "uosc"` a tile's core still loads the folder's scripts, and blik now hands uosc
its own `controls` line through the core's `script-opts`: the tile row's buttons, in the row's
order (previous, back, pause, forward, next, info, sound here, the big place, maximize, close),
each with a Material icon and the row's words as its tooltip. Pause is uosc's own `play-pause`,
so its icon follows the core. Every other button runs `script-message blik-tile WORD`; libmpv
hands that to blik's handle as a client message, the core's event thread queues the word, and
the next frame runs it through the same `tile_button` a click on the row runs. A folder whose
uosc.conf names `controls` keeps its own line, as with `timeline_style` (D-369).

Two mpv facts this leans on, probed with a headless mpv (no config, no window) before the code
went in:
- `script-opts` splits its value at commas, and uosc's line is a comma list. mpv's fixed-length
  quoting `%N%` (N the value's length in bytes) keeps it whole: the probe's
  `uosc-controls=%N%a,play-pause,b` came back as one entry.
- A profile's `script-opts=` that drops blik's entries gets them back with `change-list
  script-opts append` (D-254), which takes the rest of its argument as the value unquoted: the
  same probe through it came back whole too.

Why a broadcast (`script-message`) and not `script-message-to CLIENT` as D-394 worded it:
client.h does not name the handle `mpv_create` returns (it is "main" in mpv's code, nowhere in
its promises), and a script ignores a message it has no handler for, so a broadcast reaches
blik whatever the name is and costs nothing else.

Limits: the line is set at the core's start, so it shows the big place and maximize on a lone
tile too (they do nothing there); the controller's own buttons (T-367) stay in blik's row only;
blik's row still shows on a uosc tile, so the uosc side has both until the owner picks.

## The t369 part (video-test)
`PARTS=t369` runs both UIs on a real core in the headless rig. Two tiles windows in turn, one
helper tile on two clips each:
- `tile_ui = "blik"`, its folder's mpv.conf saying `osc=yes` and its profile appending two
  scripts (uosc and a small relay): the core ends with `osc` off and neither script loaded (a
  `script-message-to` either one fails); the strip's line sits on the tile's bottom with the
  volume at its right; a press at 3/4 of the line takes the clip to 3/4; a press at 3/10 of the
  volume sets 30 and a wheel notch adds 5; the row's last button ends 8 px from the tile's edge;
  the strip hides with the row.
- `tile_ui = "uosc"`, uosc and the relay in the profile: the core loads uosc and its
  `script-opts` hold blik's line (uosc's `play-pause` and nine `blik-tile` words); the relay,
  asked through the tile's socket, broadcasts `script-message blik-tile next` inside the core,
  and the tile's list moves; `bogus` is said on stderr; a pointer click on uosc's first control
  (previous) moves the list back through blik.

Why a relay: a tile's socket answers `script-message` itself (a client-message to the socket's
own clients, D-227), so the word never reached the core that way. The relay is the shape of a
uosc button: a script inside the core that broadcasts. uosc prints no rects for its controls, so
the click tries a few heights around uosc 5.13's defaults (32 px controls, an 8 px margin, a 40
px timeline) and reads blik's `word prev` line back.

## The measures' bench (bench/tile-ui.py)
D-394 judges the two UIs by numbers before the owner's look. `bench/tile-ui.py` runs on bench_kit's
headless sway, one window per UI and count (4 and 16 tiles of a 720p30 clip, the bar off, uosc in
the window's profile for both: a bare blik tile loads none of it). Per run: ten pause clicks on
tile 1, each timed from the press to the tile's `pause` change on its socket (blik: the row's
pause button, its rect from blik's row line; uosc: its play-pause control, whose height a first
click finds, since uosc prints no rects); then 20 s with the pointer circling the window, so
each tile's controls show as it passes, for the window's CPU, the worst tile's dropped frames and
the frame gaps. The rule, written before any run: the faster click p50 wins the speed half,
provided neither UI drops over 1 % of a tile's frames.

Under bench_kit 0.4.0 a run on testpc is a step of the kit's queue (journal 0455), so the run
itself is asked of the kit with the 0.6.139 package's binary. Its shortest form (`--quick`: 4
tiles, 3 clicks, 5 s) ran once here on the headless rig after the rig preflight passed, 16 s: both
UIs 79 ms p50 with half a millisecond between them, CPU 6 % (blik) and 9 % (uosc), no drops. Equal
clicks to the half millisecond say the time is the shared path (the 50 ms press, blik's frame, the
socket), not either UI; the full run says whether 16 tiles change that.

## The owner's side by side (h183, its route)
D-386 says a look compare opens both at once, so `h183-t369-buttons.sh` starts two tiles
windows (the same four CC0 clips, looping) and floats them side by side over the owner's
terminal, a strip of it left visible below for the Enter that ends the test. That is two blik
starts where D-353 asks for one; a compare of two settings cannot be one window. Six clicks:
three on the left (blik's line, its volume wheel, the row's pause) and three on the right
(uosc's timeline, its play/pause, its i). The script counts what blik logs: the seek, the
volume and the button lines, uosc's `word info`, and each top-left tile's pause over its socket
before it closes the windows by the pids it recorded. uosc's own timeline seeks inside mpv and
blik logs nothing for it, so that step is a y/n; the replay reads it instead (time-pos within
3 s of half the clip after the click). `route_h183` runs the script's command lines from its run
folder, floats the windows with the script's swaymsg, and finds uosc's controls' height with a
first click, as the bench does: uosc prints no rects. Both routes (the script's order and the
reverse) passed on the 0.6.139 package, 24 of 24.

## H-183, the owner's look
The owner ran h183 three times on 0.6.139 and saw every control act (the seek line in both
windows, the row's pause, the i, the volume up and down), yet the script printed FAILs. They
were the script's, not blik's. Check 6 counted only uosc's `word info`; the right window
also shows blik's row with its own i, and the owner used that one in all three runs (R.out
holds `blik: tile 1 button info` and no `word` line). The pause checks read the end state
over the socket, so a second press in run 3 read as not paused; run 2 paused the left tile
another way than the row's button. The replay could not find this: it clicks exactly where
the script means. POSTMORTEM 2026-12-19 holds it.

The owner's pick was `u`, uosc's line, "slightly better at this point", for these reasons:
- blik's line is a few pixels high (4 px, 8 px on hover), not acceptable; uosc's is thicker;
- uosc shows feedback on a press. For the media library organizer's own buttons (rate up and
  down, opening a playlist that takes seconds) feedback is critical, and those buttons live
  in blik's row in both modes;
- the volume at the right is nice, not needed: the wheel over a tile already changes the
  volume (mpv 0.42's default `WHEEL_UP add volume 2`), and blik's smaller bar is acceptable;
- uosc is more polished overall; blik's UI is a new start, to be polished over several
  /design rounds.
The pick is not final: the owner asked first whether blik's UI is faster or slower, and B-98
(bench_kit's run on testpc) has not reported. D-395 holds the rulings: the result is judged
when it comes, a tie included; if blik's UI wins, the default flips with the first polish
round. Both UIs get polish meanwhile (T-472 to T-475).

## B-98 and the owner's call
bench_kit ran B-98 on testpc's headless rig (its journal 0202), the shortest form and then
the run, once each, the box idle at both starts. No window dropped a frame. The clicks tie:
uosc's p50 is 0.37 to 0.74 ms lower, every click between 78.6 and 80.0 ms, of which the
bench's press holds 50. The CPU does not: blik's window used 6.09 against 8.99 % at 4 tiles
and 18.43 against 30.26 % at 16, uosc's Lua and its overlay drawn in every core. The owner
judged it: "blik wins, the cpu usage speaks for itself" (D-396).

One number goes against blik: its row lost exactly one click in every window (1 of 3, 1 of
10, 1 of 10); uosc lost none of 23. That is T-471's class, the h168 replay's lost pause
click, where the press reached the tile under the row (the tile took the focus) instead of
the row's button. The default flips only with that fixed and the first polish in (T-476);
uosc's tile mode goes after the owner's look (T-477).

## How to verify
- `just test`: 808 pass, among them `video_tiles::timeline::tests` (x to time, the labels, the
  volume's points and wheel steps, the strip's layout); `just test-minimal` 639.
- uosc's line: `video::tests::a_tile_s_uosc_line_sends_blik_s_words_and_reaches_mpv_whole` (one
  item per button, each tooltip free of uosc's separators, the word read back, the `%N%` quoting),
  `buttons::tests::a_word_names_the_button_whose_name_it_is`; `just test` 810.
- The run is T-369's next part: `PARTS=t369` on testpc (a press on the line moves the tile's
  position, the volume follows a press, no osc on a bare core).

## Rust KB feedback
- egui 0.38 deprecates `Id::new`; for a widget id per tile `Id::unique(name).with(n)` is what
  blik already uses (main.rs's view tiles). Clippy denies the deprecated call at once.
