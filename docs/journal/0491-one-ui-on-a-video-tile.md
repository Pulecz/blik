# 0491 - one set of controls on a video tile (T-477)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-396
- **Done when:** no tile code path names uosc, a config with `tile_ui` says what replaced it, the changed parts pass.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A video tile could draw its controls in two ways since 0.6.139: blik's own strip, or uosc's line with blik's
buttons put into it. The owner chose blik's (D-396), it has been the default since 0.6.144, and testpc's run of
B-101 missed 0 of 63 clicks on it. The second way goes now, before the single video gets blik's controls: that
work changes the same start of the player, and two kinds of tile there would have to be kept working for nobody.

**The setting is gone, a config with it is not refused.** blik is strict about words it does not know, so a removed
key would stop it at the start. The list of retired keys had one text for all ("moved to blik clip"); each entry now
says what is there instead: "video.tile_ui is no longer read (since blik 0.6.147), ignored: a video tile's
controls are blik's own strip".

**Three roles for a player, not two and a flag.** Before, a player was a viewer's or a tile's, and a tile's asked
the setting whether to be bare. A collage's cell counted as a tile and kept its scripts only because the setting
said uosc there. Now the role says it: `Viewer`, `Tile` (bare: no on-screen controls of mpv's, no scripts), `Cell`
(plays like a tile, keeps the scripts).

## Key files walked
- `crates/blik-core/src/config.rs`: `RETIRED`. `crates/blik/src/video.rs`: `Role`, `script_opts`.
- `scripts/video-test.py`: what needed scripts in a tile's player moved. `thumbnames` (each player's thumbnail
  script gets a socket name of its own) runs on two view tiles; `signal` (both players shut down in order at a
  SIGTERM) reads each player's own log instead of a script's file; `tilebuttons` reads the strip.
- `scripts/route-replay.py`: h183's route is out (it compared the two; its 4 px line went in 0.6.142).
  `bench/tile-ui.py`: blik's strip alone; the version before this commit still measures both on an older blik.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody runs tiles for uosc's chapters, menus or thumbnails. **Would break if:** the organizer's
  users miss them; the strip gets none of these in a tile, only the single video does (T-496 to T-498).
- The `signal` part takes "Destroying client handle" in mpv's log as the sign of an orderly end; a new libmpv may
  word it differently, and the part would fail, not pass by mistake. After a SIGKILL the line is not there.
- A view tile's video still runs the profile's uosc: that is the single view's setting, next in T-495.

## Rust KB feedback
none

## How to verify
`PARTS=progressbar,thumbnames,signal,tilebuttons,t369,rowclick,firstrow just video-test` (47 checks, 37 s);
`ROUTES=h184` and `ROUTES=h185` of the route replay; a config with `[video] tile_ui = "uosc"`: one line, then tiles.
