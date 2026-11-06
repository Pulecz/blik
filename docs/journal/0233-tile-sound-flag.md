# 0233 - The tiles' sound as a flag for a media library organizer (T-176), and the layout's name on the plate (T-177)

- **Date:** 2026-11-06
- **Commits:** (this commit); T-177's fix 86c503f; the rulings 9248512
- **Tier:** 2 (T-176); T-177 was a tier 1 fix
- **Decisions:** D-230 (the flag), D-210 (blik's default stays `focused`), D-229 (amended:
  the layout's name on the status plate), D-150 (the plate)
- **Done when (TASKS T-176, agreed 2026-11-06, D-230):** `--tile-sound=all|focused` (and the
  spaced form) on `blik --tiles` and on `blik --tile-into` overrides `[video] tile_sound`
  for that window, and the helper passes it to the window it starts; a bad value exits 2;
  checked headless: a helper with `--tile-sound=all` gives tiles that stay unmuted over Tab,
  a `mute yes` sent to a tile's socket survives Tab, `--tile-sound=focused` overrides a
  config `all`; shipped in the next release, and a media library organizer gets a handoff with the version.

> Plain English for an owner who does not read Rust fluently.

## What + why
a media library organizer plays a selection as tiles in one blik window (its T-530). For those, the owner wants
every tile's sound (2026-11-01: "For a media library organizer All tiles, mixed, config to have only one the
focused tile playing and that is a default"). Before this, only `[video] tile_sound` in
blik's config could say "all". The owner's own blik reads that same file, so setting it
there would also change blik's own shift+w tiles, which the ruling keeps at "focused". With
"focused", blik also re-mutes every tile at each focus move, which undoes a `mute no` that
a media library organizer sends.

a media library organizer offered two forms: a flag, or a socket property. The owner picked the flag (D-230).
a media library organizer starts each tile with `blik --tile-into=...`, so it adds `--tile-sound=all` there. The
first helper starts the window and passes the flag on, as it already does with
`--mpv-profile`.

## How it works
- `--tile-sound=all` or `--tile-sound all` is read before mpv's `--name=value` flags.
  Without that order, blik would hand it to its mpv-flag reader, which refuses names it does
  not know. A word other than `all` or `focused` is a usage error naming the two (exit 2),
  as `--tiles=` does with its layouts.
- The flag sets this window's `tiles_cfg.sound` before the first tile starts. It holds for
  every tile the window opens, shift+w's tiles included.
- The helper (`tile_into.rs`) builds the window's command line from its own flags. The `=`
  form already passed through, since any `--name=value` does. The spaced form needed
  `--tile-sound` in the list of flags whose value is the next word; otherwise `all` would
  have been taken for a file.
- With `all`, blik never sets a tile's `mute`, so a `set_property mute yes` that a media library organizer sends
  to one tile's socket stays until a media library organizer changes it.
- blik-core's `TileSound` got `NAMES` and `from_name`, so the config key and the flag read
  the same two words.

## T-177: the layout's name the owner did not see
In H-97 the owner saw every layout change, but not the name `layout: best` that 0.6.60 drew
for 1.5 s in the focused tile's corner. A headless screenshot showed the name was there, but
small: about 85x14 px. mpv scales its on-screen font to the tile's height (30 points per 720
lines), and the owner's clip was bright snow. The fix (86c503f) puts `tiles: layout NAME` on
blik's own status plate, where blik's other feedback appears: dark, and fading after 5 s. A
set that does not change the layout says nothing, since a media library organizer sends the same layout once per
tile. The tiles part now waits for the start hint to fade, presses alt+l, and counts bright
bytes in the plate's strip: 0 before, 915 after.

The first full run of the new check failed once (2579 bright bytes "before"). blik prints
"status faded" in the frame that drops the line, and the screen shows that frame only on the
next one, so the grab saw the old hint. A 0.3 s pause before that grab fixed it; this commit
carries it.

## Measured (headless rig at DP-1's 3440x1440, desktop, the release build)
- `PARTS=tiles,tilesock just video-test`: 51 of 51 PASS. The new checks:
  - `--tile-sound=focused` over a config "all": only tile 1 starts unmuted;
    `--tile-sound=loud` exits 2 ("blik: --tile-sound: 'loud' is not one of focused | all");
  - two helpers with `--tile-sound=all` start one window, and both tiles are unmuted, before
    Tab and after it;
  - `mute yes` on tile 1's socket holds over two Tabs (`[True, False]`);
  - alt+l puts the layout's name on the plate (T-177).
- `just test` 508, `just test-minimal` 437, `just ipc-test` 161 of 161, clippy with the
  package features and with `--no-default-features` (0 warnings), `just fmt-check`.
- The package (dist/blik-0.6.61-1, makepkg's check() 508 passed; binary sha256 efa1ea42...):
  `just installed-test` on its extracted binary, chrome 33 of 33 and dialog 29 of 29. Its
  video part was refused by the rig's load guard (2.26 foreign busy cores, bar 1.5) after
  those two had run for about ten minutes. Rerun alone once the box was free: 209 of 209.
  installed-test now reads the rig's load check first (`scripts/rig-preflight.py`), so a busy
  box stops it in a second (the owner: "not that you run for 10 minutes and then realize the
  load was too high!").

## Concepts explained
- **Flag order.** blik takes mpv's own flags in their `--name=value` form, so a controller
  that drives mpv can pass them unchanged. A flag of blik's own with an `=` has to be
  matched before that catch-all, or the catch-all claims it. `--tiles=` and `--tile-into=`
  work the same way.
- **One window, the first helper's flags.** Several helpers can start at once. Only one
  window wins the socket, and its command line is the one its helper built. A later helper's
  flags never reach a window that is already running, so a media library organizer passes the same flags on every
  helper.

## Key files walked
- `crates/blik/src/main.rs`: `parse_tile_sound`, the `--tile-sound` arms, `tiles_cfg.sound`.
- `crates/blik/src/tile_into.rs`: `VALUE_FLAGS`, and its test with both forms.
- `crates/blik-core/src/config.rs`: `TileSound::NAMES`, `TileSound::from_name`.
- `crates/blik/src/video_tiles.rs`: `Tiles::set_layout` returns the plate's line (T-177).
- `scripts/video-test.py`: the `--tile-sound` checks in `tiles_part` and `tilesock_part`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer passes `--tile-sound=all` on every helper of a selection. **Would break
  if:** a media library organizer starts one helper without it and that helper wins the window. The window then
  plays `focused`, and the flag on later helpers does nothing. The handoff tells a media library organizer to
  pass it on every helper.
- **Assumed:** a flag that names the window's sound at its start is enough; a media library organizer fixes it
  once per selection. **Would break if:** a media library organizer wants to switch a running window between all
  and focused. Then the socket property (D-230's form not taken) is the way, and it is a new
  row.
- **Risk:** the plate is 13 px text at the bottom left. If the owner looks only at the
  tiles, a 5 s plate may still go unread. H-98 asks.

## The owner's package test (H-98, 2026-11-06)
- The installed package 0.6.61-1 (its /usr/bin/blik sha256 efa1ea42... is the binary the
  installed-test ran on, D-228), three CC0 1080p clips as tiles: two CHECK ok (the version,
  three clips); after alt+l, "tiles: layout best" on the plate answered yes (T-177 closed);
  notes "no". The owner: "h98 done". Tagged v0.6.61.

## How to verify
- `PARTS=tiles just video-test` (31 checks), `PARTS=tilesock just video-test` (20).
- `cargo test -p blik-core tile_sound`, `cargo test -p blik tile_into`.
- On a screen: the owner's H-98 (h98.sh).
