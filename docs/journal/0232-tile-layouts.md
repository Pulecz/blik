# 0232 - The tiles' layouts centre and best, alt+l and `blik-tiles-layout` (T-170)

- **Date:** 2026-11-06
- **Commits:** (this commit); the ruling 247bc79
- **Tier:** 2
- **Decisions:** D-229 (the layouts, alt+l, the property), D-226 (the tiles), D-219 (one list looks
  the same in blik and in a media library organizer)
- **Done when (TASKS T-170, agreed 2026-11-06, D-229):** `blik --tiles=centre|best` and `[video]
  tiles_layout` take two layouts beside grid; alt+l cycles grid -> centre -> best over the open
  tiles and the focused tile shows the layout's name for a moment; centre and best as a media library organizer's
  templates, cells sized for 16:9, each video fit inside its cell; pure functions in blik-core
  `collage` with table tests on a media library organizer's numbers; a property `blik-tiles-layout` on the window's
  socket and on every tile's socket sets the whole window's layout; the picture collage keeps its
  four; checked headless; released as 0.6.60 with the owner's look.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer lets the owner play a selection as several windows by a template: grid (the default),
centre (item 2 big in the middle, the others down the sides) and best (the layout whose smallest
window is biggest; for three 16:9 videos on the 3440x1440 screen, one 2160x1215 and two 1280x720
beside it). blik's tiles had only grid. Now they have all three, computed the way a media library organizer computes
them (its `internal/mpv/tile.go`), so a list looks the same in one blik window as in a media library organizer's
several (D-219).

The owner picked two things (D-229): alt+l as the key that cycles them (mpv binds no alt+l, so no
mpv key is lost inside a tile), and a socket property `blik-tiles-layout`. With the property, a media library organizer
can set its selection's template from the code it already runs for each player: any tile's socket
takes the set, and the whole window follows.

## How the two layouts are built
- **centre:** the side cell is a quarter of the width, or less when the side holds more rows (n /
  2 of them). The middle cell is twice a side cell's width. Tile 1 goes left top, tile 2 in the
  middle (vertically centred), tile 3 right top, then 4 under 1, 5 under 3, and so on. The whole
  row of columns is centred across the window. a media library organizer stops at 7 windows; blik's tiles go to 9, and
  8 or 9 simply keep going down the sides (4 a side).
- **best:** blik tries every grid (1 to n rows, a short last row centred) and, from three tiles,
  "one big on the left, the rest stacked on its right". It keeps the candidate whose smallest video
  is biggest; when two are equal within a square point, the one that covers more of the window
  wins. That tie is what puts three videos into one big and two small: the 2 x 2 grid and the big
  layout both make the small ones 1280x720, and the big layout covers more.
- **Both** size their cells for 16:9 (`TILE_ASPECT`, a media library organizer's `TileAspect`) and then fit each video
  inside its cell at its own shape. A portrait phone clip gets a narrow picture in a 16:9 cell, as
  it gets a black band in a media library organizer's 16:9 windows.
- blik keeps its 4-point gap between tiles; a media library organizer's windows have none. The table tests run at gap
  0 and match a media library organizer's numbers within a point (a media library organizer rounds down to whole pixels: 483 where blik
  computes 483.75).

## The key and the property
- alt+l (`[keys.tiles]`, command `tiles_layout`) moves to the next of grid, centre, best. The
  focused tile's mpv shows `layout: centre` for 1.5 s (its `show-text`; SUPERSEDED 2026-11-06 by
  T-177: the owner did not see it in H-97, so the name goes on blik's status plate, POSTMORTEM),
  and `--verbose` prints `blik: tiles layout centre`.
- `blik-tiles-layout` reads the layout's name on the window's socket and on every tile's socket
  (null without tiles), takes a set there (a name outside the three is "invalid parameter", and
  the line never reaches a tile's mpv), and observers see each change.
- `--tiles=LAYOUT` and `[video] tiles_layout` take the three. The picture collage's `[collage]
  layouts` still takes only its four: centre or best there warns and is left out.

## Measured (headless rig at DP-1's 3440x1440, desktop, the release build)
- `PARTS=tiles,tilesock just video-test`: 47 of 47 PASS. The new checks:
  - `--tiles=best` with three 1080p clips: tile 1 at 2181x1227, tiles 2 and 3 at 1255x706 stacked
    on its right;
  - the window socket reads `best`;
  - alt+l goes grid -> centre -> best, each layout laid out;
  - centre: side tiles 858x483, the middle 1716x965 at x 862;
  - `set_property blik-tiles-layout centre` on the window socket lays it out; `masonry` is refused;
  - `[video] tiles_layout = "centre"` opens in centre;
  - on a tile's socket (tilesock): a set on tile 1's socket lays the window out, tile 2's observer
    gets `best`, the window socket reads it, and `mosaic` is refused.
- `just test` 507, `just test-minimal` 436, `just ipc-test` 161 of 161, clippy with the package
  features and with `--no-default-features` (0 warnings), `cargo check` with `video` alone and
  `ipc` alone, `just fmt-check`.

## Concepts explained
- **A pure layout function.** Each layout takes the window's size, the videos' shapes and the gap,
  and returns one rectangle per video. It never touches the window, so the table tests can feed it
  a media library organizer's exact screen and compare numbers.
- **A tie-break on area.** Two layouts can make their smallest tile exactly as big. "Covers more of
  the screen" then picks the one that wastes less, which is why best for three is not a 2 x 2 grid
  with one empty cell.

## Key files walked
- `crates/blik-core/src/collage.rs`: `Layout::Centre`, `Layout::Best`, `Layout::TILES`,
  `next_tile_layout`, `centre`, `best_tiles`, `tile_grid`, `tile_big`, `TILE_ASPECT`, and their
  tests.
- `crates/blik-core/src/ipc.rs`: `Prop::TilesLayout`, `SetProp::TilesLayout`.
- `crates/blik-core/src/input.rs`: `Command::TilesLayout`, alt+l in `[keys.tiles]`.
- `crates/blik-core/src/config.rs`: `[video] tiles_layout` over the three; `[collage] layouts`
  keeps the four.
- `crates/blik/src/video_tiles.rs`: `Tiles::layout`, `Tiles::set_layout`.
- `crates/blik/src/ipc.rs`: `tiles_layout_value`, `tiles_layout_set`, the property kept from the
  tiles' mpv on both sockets.
- `scripts/video-test.py`: the layout block of `tiles_part` and the property check in
  `tilesock_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 16:9 cells fit the owner's and a media library organizer's lists, which are mostly 16:9 videos. **Would
  break if:** a list is mostly portrait phone clips. Every tile then holds a narrow picture in a
  wide cell, and grid, which sizes by the videos' own shapes, would be the better choice. The owner
  can keep grid for those.
- **Assumed:** a set on one tile's socket changing the whole window is what a media library organizer wants (its template
  belongs to the selection, not to one player). **Would break if:** two controllers drive one
  tiles window with different templates: the last set wins.
- **Risk:** the `show-text` name goes to the focused tile's mpv only. While that tile is starting
  (no core yet) nothing shows; the layout still changes. (It broke the other way: the name showed
  but too small to see, T-177.)

## The owner's package test (H-97, 2026-11-06)
- First run: the version check FAILed (0.6.59; the `pacman -U` step had not run, pacman.log has no
  0.6.60 line), and h97.sh went on: 0.6.59 refuses `--tiles=centre` with a usage error, so the GUI
  step printed "blik exited with 2" and the owner answered n. The script now stops at a version
  mismatch (POSTMORTEM 2026-11-06).
- Second run, after the install at 18:28: the installed package 0.6.60-1 (its /usr/bin/blik
  sha256 e190847e... is the binary the installed-test ran on, D-228), three CC0 1080p clips:
  two CHECK ok (the version, three clips); centre, best and grid answered yes; the name `layout:
  best` on the outlined tile was NOT seen ("I did not see 'layout: best'"); notes "no". The owner:
  "0.6.60. installed H-97 ran fine". Tagged v0.6.60; the missing name is T-177.

## How to verify
- `PARTS=tiles just video-test` (29 checks), `PARTS=tilesock just video-test` (18).
- `cargo test -p blik-core collage` (13), `config::` (49).
- On a screen: the owner's H-97 (h97.sh): passed 2026-11-06 but for the layout's name (T-177).
