# 0266 - Esc never quits the tiles window; the grid keys on a video (T-207)

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-259 (this change), D-226 (the tiles' keys, amended), D-247 (the profile on a
  video, amended), D-155 (Shift+Enter beside F8)
- **Done when:** (agreed with the plan, 2026-11-08) Esc over a filled tile returns it to its
  cell and over the tiles closes nothing; F8 and Shift+Enter on a clip under `--keys=mpv` open
  and close the grid, headless; unit tests on both key sets and over an old tiles table;
  `just test`

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The media library organizer's round 0342 carried two small asks forward from its earlier
handoff. Both come from the owner's own words:
- "I said I don't want esc to close things by accident!": in the tiles window Esc was `quit`,
  and one press closed every tile. The owner ruled "Tiles window, both key sets": Esc never
  quits there, with blik's own keys or with mpv's. It now returns a filled tile to its cell,
  else leaves fullscreen, else does nothing. q still closes one tile, and the last q quits.
- "blik shift+enter opens grid for both videos and images": under `--keys=mpv`, F8 and
  Shift+Enter opened the grid on a picture but not on a video, where Enter is "next file"
  (D-247). They now open it on a video too. Shift+Enter is also the grid with blik's own keys,
  beside Enter, in the viewer, the grid and on a video.

`blik --version` names both (`tiles-esc`, `video-grid-keys`), so the media library organizer
can drop its own key binds for them only on a blik that has the change.

## Concepts explained
- **Why the profile also carries the Esc line.** blik's first start writes the whole
  config file, every key table included (D-124). The owner's file therefore says
  `escape = "quit"` in `[keys.tiles]`, and the file wins over the built-in defaults. Changing
  the default alone would reach new users only. The mpv profile is laid over the config's
  tables after they load (D-154), so a line in the profile holds whatever the file says.
  The media library organizer's helpers start with `--keys=mpv` and read the owner's config,
  so they get the new Esc at once. blik's own keys, from the owner's file, keep the old line
  until it is merged from `config.toml.new` (blik's pacnew-style notice of new defaults).
  That is the usual way a changed default reaches an existing config; h112 says so.
- **A filled tile goes back first.** Esc is the command `fullscreen_off`. Over the tiles it
  first asks the tiles whether one fills the window, and only if none does it leaves
  fullscreen. One key press undoes the last "make it big", whichever that was.
- **A plain tile keeps F8 for its mpv.** A tile today is a bare mpv (D-226): every key the
  tiles table does not hold goes to it, and mpv's F8 is its playlist overlay. The grid inside
  a tile needs a tile that is a blik view, which is T-208.

## Key files walked
- `crates/blik-core/src/input.rs`: the tiles table's Esc, Shift+Enter in three tables, the
  profile's three new lines, `apply_profile` over the tiles table; two tests.
- `crates/blik-core/default-config.toml`: the same keys in the template.
- `crates/blik/src/video_tiles.rs`: `tiles_unfill`; `crates/blik/src/main.rs`: `fullscreen_off`
  asks it first, the two feature words.
- `scripts/video-test.py`: two checks in the tiles part, one in mpvkeys.

## Measured
- `PARTS=tiles,mpvkeys just video-test` 37/37, among them:
  - alt+Enter fills tile 3, Esc returns it to its cell, and blik runs on;
  - Esc again, nothing filled, windowed: all six tiles stay;
  - on a clip under `--keys=mpv`: Shift+Enter grid on, F8 off, F8 on, Shift+Enter off.
- `just test` passes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no one uses Esc to close the tiles window on purpose. **Would break if:** a
  user's habit is Esc to leave the tiles; then q (one tile at a time) or shift+w (back to the
  viewer, when shift+w opened them) is the way, and a key for "close all tiles" would be a
  new row. **DESIGN bet:** D-259.
- **Assumed:** mpv's F8 playlist overlay on a video is not missed under the profile. **Would
  break if:** the media library organizer or the owner used it to see the list's names;
  blik's grid shows the list instead.

## How to verify
- `cargo test -p blik-core --lib -- input` (the profile test and the old-tiles-table test).
- `PARTS=tiles,mpvkeys just video-test`.
