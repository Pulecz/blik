# 0229 - Video tiles: several videos in one window, each tile an mpv (T-161)

- **Date:** 2026-11-06
- **Commits:** (this commit); the rulings 6beecfa
- **Tier:** 2
- **Decisions:** D-226 (the tiles), D-210 (the sound), D-219 (amended: the collage's layouts),
  D-225 (spike S27's bar, PASS)
- **Done when (TASKS T-161, agreed 2026-11-06, D-226):** `blik --tiles[=grid] FILES` (or
  shift+w) opens one window with N = min(videos, `[video] tiles`, 9) tiles, each its own libmpv
  core and list (more files dealt: tile k plays k, k+N, ...), laid out by the collage's grid
  with each video's own shape; Tab / shift+Tab / alt+arrows / a click move the focus, every other
  key goes to the focused tile's mpv; a double click (or alt+enter) fills the window and back;
  q or the core's own quit closes a tile, the last closes blik (or, after shift+w, returns to the
  viewer); `[video] tile_sound`; the window socket answers for the focused tile; wgpu refuses;
  `PARTS=tiles just video-test` checks each line headless; released as 0.6.58.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer plays a selection of videos as several blik windows and places them on sway itself; the
owner's note: that plays fine, "the issue is the organizing of each window in that player".
Spike S27 showed one blik window with six players inside costs less than six windows (journal
0228). The owner then ruled what a tile is (D-226): an mpv of its own, with its own list, as
a media library organizer asked ("each tile with its own list ... each tile driven as one mpv is today"), not a cell
of blik's one list. So a tile is one more copy of the player blik already embeds for a single
video (`video::Video`, D-179), started with one difference: its list plays through by mpv's own
playlist, and the last file holds its last frame.

`blik --tiles FILES` takes the videos among the files; shift+w does the same from the viewer
or the grid with the marked videos, else the videos from the cursor on. With more files than
tiles they are dealt the way a media library organizer deals a selection over its windows: tile 1 plays files 1 and
7, tile 2 plays 2 and 8, ... (`blik_core::tiles::deal`, its test is a media library organizer's own example of ten
videos in seven windows). The tiles are laid out by the collage's grid function, each at its
video's shape (16:9 until mpv reports it).

The keys are a new table, `[keys.tiles]`: Tab / shift+Tab and alt+arrows move the focus (an
accent outline), alt+enter or a double click fills the window with the focused tile, q closes
it, shift+w goes back, Esc quits as on a single video; every other key goes to the focused
tile's mpv by its input.conf name, so its arrows seek and space pauses, as D-180 does for one
video. The mouse goes to the tile under it, so mpv's on-screen controller and uosc's buttons
work in each tile. With `[video] tile_sound = "focused"` (the default) only the focused tile
plays its sound; `"all"` mixes every tile (a media library organizer's setting).

Until T-169 gives each tile its own socket, the window's `--input-ipc-server` answers for the
focused tile: a `get_property path` or a `loadlist` goes to that tile's mpv; `focused`,
observing, key bindings, messages, the on-screen text and `quit` stay the window's.

## Measured (headless rig at DP-1's 3440x1440, desktop, the release build)
- `PARTS=tiles just video-test`: 22 of 22 checks PASS in 20 s. Eight S22 clips (1080p60 H.264,
  HEVC, AV1) over six tiles: tiles 1 and 2 hold two files, 3 to 6 one; a 3 x 2 grid of 1144 x
  644 tiles; every tile on vaapi, time-pos past 2 s; no tile dropped a frame over 10 s (the
  counters 0-2 from the start stayed where they were); Tab, alt+Right, alt+Down, a click and a
  double click move the focus or fill the window as written; the socket's `path` is the focused
  tile's file; q closed the six tiles one by one and blik exited 0; `tile_sound = "all"` started
  three tiles unmuted; shift+w from a folder of two pictures and three videos opened three tiles
  and shift+w closed them; `--tiles` with `renderer = "vulkan"` exited 2 with its line.
- Then Space (the focused tile's mpv pauses and resumes) joined the part for the owner's test
  (H-94 presses it): 23 of 23 PASS; `just installed-test target/release/blik` on 0.6.58: chrome
  33, dialog 29, video 180 (158 + the 22 above) PASS.
- The single-video parts (keys, end, riffle, grid, loadlist, slideshow_video, uosc, edl): 71 of
  71 PASS, since `Video::new` gained its `Role`.
- `just test` 501 PASS, `just test-minimal` 432 PASS, clippy zero warnings both ways, fmt clean.

## The owner's package test (H-94, 2026-11-06)
- The installed package 0.6.58-1, six CC0 1080p clips with sound as tiles (h94.log): one sound,
  the outline, Tab, alt+Right / alt+Down, Space only in the outlined tile, double click fill,
  click focus, q tile by tile until blik closed, smooth side by side, shift+w from the photo and
  back: nine answers yes; notes "no". Tagged v0.6.58.
- `just installed-test` on the installed binary (it has `chrome-icons`, the release build did
  not, so it ran again): chrome 33, dialog 29 PASS; video 180 of 181, the one FAIL "a video's
  grid frame takes at most 150 ms (median)": 165 ms. It ran at 06:43:10, 54 s after the owner
  started a game at 06:42:16 (787 % CPU with a screen recorder, load1 16.6), and passed on the
  release build earlier the same day: the owner's load, not blik; the grid part runs again on an
  idle box with T-169's checks (journal 0230).

## Found while testing
- After the last tile's q under `--tiles`, the window still drew a frame or two before it
  closed, and in those frames the viewer saw blik's list (the same files) and started its own
  core on file 1. The tiles now stay in place, marked as quitting, until the window goes; the
  test checks that no `video load` line appears on the way out.
- Test-only: the first layout line is for eframe's first window size (1280 x 800), the next for
  the window's own; and a second double click within egui's double-click time of the first pair
  counts as a triple click, so the test waits 0.6 s between pairs as a hand does.

## Concepts explained
- **A role for one player type.** The tiles reuse blik's own `Video` (one libmpv core and its
  OpenGL renderer) with a `Role`: the viewer's core keeps every file open at its end so blik's
  end rule decides what comes next (D-184); a tile's core lets mpv play its list through.
- **The shape from an observer.** Each core reports `video-params/aspect` on its own event
  thread into an atomic number, so the window thread never waits on mpv for a tile's shape.
- **A texture eframe keeps.** eframe 0.36.2 can register an OpenGL texture but has no call to
  free one; a closed tile shrinks its texture to one pixel, so only its name stays.

## Key files walked
- `crates/blik/src/video_tiles.rs` (NEW) - `Tiles` (the tiles, focus, fill, quitting),
  `tiles_open` (the deal), `tiles_frame` (start the cores, close the ones that quit, the sound,
  the layout, each core's frame), `tiles_content` (draw, outline, clicks, the pointer to the
  tile under it), `tiles_command`, `tiles_key`.
- `crates/blik/src/video.rs` - `Role`, `load_list`, `aspect`, `close` shrinking its texture.
- `crates/blik/src/ipc.rs` - `video_ipc`, `prop_value`: the focused tile answers.
- `crates/blik/src/main.rs` - `--tiles[=grid]`, the key mode, the content branch, `on_exit`.
- `crates/blik-core/src/tiles.rs` (NEW) - `count`, `deal`, `step`; `input.rs` `Mode::Tiles`
  and the tile commands; `config.rs` `[video] tiles`, `tiles_layout`, `tile_sound`.
- `scripts/video-test.py` - `tiles_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** S27's numbers hold for blik's window (egui, the outline, six renders on the
  window thread). **Would break if:** a slower GPU or a busier window drops frames; the headless
  run dropped none over 10 s; a fleet run would tell.
- **Assumed:** a hidden tile (another fills the window) keeps rendering at its grid size, so
  its mpv never waits on blik. **Would break if:** six renders at grid size cost too much while
  one fills a 4K window; not measured.
- **Assumed:** the window socket answering for the focused tile is enough for a media library organizer until T-169.
  **Would break if:** a media library organizer needs every tile's time at once; T-169 is that.
- **Risk:** each closed tile leaves a one-pixel texture name and a few bytes of wake state for
  the process; a session that opens and closes thousands of tiles would collect them.
- **Deviation from the plan:** `--tiles` with `--single` is allowed (one tile), not refused;
  `--compare-pairs` and `--grid` are refused.

## How to verify
- `PARTS=tiles just video-test` (about 20 s): 23 checks.
- `just test`, `just test-minimal`, clippy with the package features and with
  `--no-default-features`, `just fmt-check`.
- On a screen: the owner's H-94 (h94.sh).
