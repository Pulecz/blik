# 0386 - Colour management and the tiles' sound as commands for the session (T-340)

- **Date:** 2026-11-24
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-344 (the two commands as built), D-331 (the palette's scope), D-285, D-210
- **Done when:** the two commands with config ids, the plate's line naming the state and "this
  session"; the shown picture redrawn at once for colour management (a chrome-test or
  plugin-test case on the colour card); the tiles' sound case in `PARTS=tiles just video-test`.

> Plain English for an owner who does not read Rust fluently.

## What + why
Two settings that only the config file could change are now commands, so the palette (`:`)
and `[keys]` reach them while blik runs (DESIGN 36.3 item 5):
- `colour_management_toggle`: `[view] colour_management` on or off. The plate says
  "colour management off (this session)". The palette's row says "- on" while it is on.
- `tile_sound_focused` and `tile_sound_all`: `[video] tile_sound` by name. The plate says
  "tile sound: every tile (this session)". They are two picks, not a toggle, the same way
  D-343 made the orders and the themes picks.

Neither writes config.toml, so the next start has the file's setting again. That is the case
against: a setting the file does not show. The plate's "(this session)" says so each time.

## Concepts explained
- **Why colour management needs a fresh decode.** blik converts a picture's colours to sRGB
  while decoding it (T-052), not while drawing. A switch therefore drops every decoded
  picture, thumbnail and texture: the viewer's, a spread's, compare's reference, the
  collage's cells and the grid's. The current window then decodes again, the shown picture
  first. The switch is one flag for the whole process, so a tiles window's view tiles drop
  theirs too. One thing keeps its old colours: the disk thumbnail cache (T-015, off by
  default) keeps the thumbnails it already wrote, as it does when the config changes between
  starts.
- **Why the tiles' sound needs each tile's own mute.** Under "focused", blik mutes every tile
  but the focused one, and remembers each tile's own mute (the user's m, T-223). Switching to
  "all" gives every tile its own mute back. A tile paused for another tile's fill stays muted,
  and gets its own mute back at the release. Switching to "focused" takes each core's mute as
  heard as its own, and the next frame mutes all but the focused tile. The collage's video
  cells follow too: under "all" blik mutes none, under "focused" the next frame mutes all but
  the cursor's cell. Neither command needs the tiles open; with none open, it sets the value
  that the next tiles window or collage uses.

## Key files walked
- `crates/blik-core/src/input.rs`: `ColourManagementToggle`, `TileSoundTo(TileSound)`, their
  ids, phrases, groups, parse arms and places in `Command::all`.
- `crates/blik-core/src/palette.rs`: both need nothing open; the tile sound is refused in a
  build without videos; the test.
- `crates/blik/src/palette_ui.rs`: `colour_management_toggle`, `forget_decoded`,
  `tile_sound_to`.
- `crates/blik/src/video_tiles.rs`: `Tiles::sound_to`, `views_forget_decoded`.
- `crates/blik/src/collage_video.rs`: `cells_sound_to`. `crates/blik/src/video.rs`: `OwnMute::own`
  and `take`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** dropping the decoded caches is cheap enough for a key. **Would break if:** the
  window holds a 216 MP picture; then the switch costs one full decode, as opening it did.
  **DESIGN bet:** D-344.
- **Assumed:** a core's mute as heard under "all" is the user's own. **Would break if:** a
  script mutes a tile; then that mute becomes the tile's own when switching to "focused", the
  same as a press of m would. **DESIGN bet:** D-269, D-344.

## How to verify
- `just test` (721; palette.rs's refusal test: the tile sound refused without videos and
  accepted with them, colour management always), `just test-minimal` (580), both clippy runs
  and `just fmt-check` clean.
- `python -I scripts/chrome-test.py`: 93 of 93. The case opens a Display P3 card, (200, 100,
  0) tagged P3. Its centre pixel on screen reads (215, 93, 0) with management on. After `:`,
  `colour management`, Enter, the plate line comes, the picture's `blik: showing` line comes
  again (decoded anew), and the pixel reads (200, 100, 0), the file's own bytes. A second
  switch gives (215, 93, 0) again.
- `PARTS=tiles just video-test`: 26 of 26. In six tiles, tiles 2-6 start muted. `tile sound
  every` + Enter, then Tab through tiles 2-6: each core reads `mute` false, and no Tab printed
  a `tile N sound` line, which is what "focused" prints when a Tab gives a tile the sound.
  Then `tile sound focused` + Enter: the next frame says `blik: tile 1 sound` again. The part
  takes 15 s (14 before).
