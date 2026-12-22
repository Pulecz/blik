# 0423 - the media library organizer's round 0374's two: a greyed tile button, the tiles bar hidden at the start

- **Date:** 2026-11-26
- **Commits:** the `feat: button_state ... --tiles-bar-hidden` commit
- **Tier:** 2
- **Decisions:** D-382 (`button_state`), D-383 (`--tiles-bar-hidden`); DESIGN 40.2, 40.5
- **Done when:** video-test tilectl: off greys the button on that tile only and its click sends no
  client-message, on sends again, an unknown ID errors; video-test tilebar: no bar in the first
  frames with the flag, the edge shows it, leaving hides it; the usage error with 0

> Plain English for an owner who does not read Rust fluently.

## What + why
The media library organizer asked for two things in round 0374, and the owner ruled "Both in
0.6.131":
- **A greyed button.** A media already rated five stars needs no "rate up" button. The media
  library organizer can now grey that button on that one tile, and a click on a greyed button
  does nothing.
- **The bar hidden at the start.** The tiles window's bar shows for 3 s at the open, then hides.
  With `--tiles-bar-hidden` the window starts with the bar already away; the pointer at the
  window's edge brings it back, as before.

## Concepts explained
- **Where the grey state lives:**
  - A tile row is built each frame from two lists: the window's tile buttons and the tile's own.
  - The greyed IDs are a set kept per tile, apart from both lists. So greying one of the
    window's buttons on one tile leaves it lit on the others.
  - When the row is built, each button gets an `off` flag from that set.
- **egui's `add_enabled(false, ...)`:**
  - It draws a widget in the theme's disabled look and reports no click.
  - The row and the more list both use it, so a greyed button looks and acts the same in both.
  - The row still keeps the press from the tile underneath, so a click on a grey button does not
    pause the video.
- **A view tile:** its socket belongs to the blik view inside it, which does not hold the
  window's button list. The window copies its tile-button IDs into each view before the view
  reads its socket, so the view can grey those too.
- **The bar's clock:**
  - The hide mode remembers when a reason to show the bar last held, and shows the bar for 3 s
    after that.
  - Until now the window's open counted as such a reason. With the flag, the clock starts empty
    (`None`), so the first frame already has the bar away.

## Key files walked
- `crates/blik-core/src/ipc.rs` - `IpcCommand::ButtonState`, its parse and test.
- `crates/blik/src/video_tiles/ctl.rs`:
  - `button_state`: the tile's set, or the view's set; the window's socket refused;
  - `tile_ctls`: each button's `off` from the set;
  - `ctl_click`: sends nothing when the button is off.
- `crates/blik/src/video_tiles/buttons.rs`, `more.rs` - the grey draw; `blik: tile N off ...`.
- `crates/blik/src/video_tiles.rs`:
  - `TilesCfg::bar_start_hidden`, `bar_held_at` as an `Option`;
  - `tiles_views_logic` hands the views the window's IDs.
- `crates/blik/src/main.rs` - the flag, its two usage errors, the `--version` words.
- `crates/blik/src/tile_into.rs` - a helper passes `--tiles-bar-hidden` to the window it starts.
- `scripts/video-test.py` - the tilectl and tilebar checks.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the media library organizer sends `button_state` at each file and rating change,
  as D-382 has it. **Would break if:** the organizer forgets a change; that tile's button stays
  grey or lit wrongly until the next send. **DESIGN bet:** D-382.
- **Assumed:** the bar may stay hidden until the pointer reaches the edge. **Would break if:** a
  user never finds it. The flag is per start and the media library organizer's choice.
- **Assumed:** a helper that loads the config before passing the flag sees the same config as
  the window. **Would break if:** the two get different `--config` paths; both get the same
  argument list.

## How to verify
`PARTS=tilectl,tilebar just video-test`: the `button_state` and `--tiles-bar-hidden` checks.
`cargo test -p blik tile_into`: the helper passes the flag on.
