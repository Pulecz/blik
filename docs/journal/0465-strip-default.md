# 0465 - video tiles default to blik's own strip (T-476)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-396 (blik's controls chosen on B-98's numbers), D-403 (the strip), D-394
- **Done when:** `[video] tile_ui` defaults to "blik"; t369 and h185's routes pass on it; a
  rerun of B-98's bench on 0.6.144 (bench_kit) shows no missed click; the owner's look is
  h185-tile-sound.sh (H-189).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
B-98 (testpc, bench_kit) found blik's own tile controls as reliable as uosc's line at less CPU
(D-396), and the owner's look at round 2 (H-188 on 0.6.143: h184's 13 checks ok, amber presses
yes, "make blik's strip the default" yes) closed the wait. So a config with no `tile_ui` now
gets blik's strip: each tile's core starts bare (no osc, no scripts) and blik draws previous,
back, pause, forward, next, the band and the speaker along the tile's bottom, with info,
maximize, close and a controller's buttons in the top row. `tile_ui = "uosc"` keeps uosc's mode
until T-477 removes it.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A default in three places:** the parser's fallback (`unwrap_or`), the `Default` value of the
  config struct, and the name `section_choice` reports when a value is missing; all three say
  "blik", and the config test reads the default back from an empty config.
- **The commented default config:** `default-config.toml` is what `config.toml.new` is written
  from, so its `# tile_ui = "blik"` line and its text are what a user reads.

## Key files walked
- `crates/blik-core/src/config.rs` (`video_tile_ui`, `TileUi`, its test),
  `crates/blik-core/default-config.toml`, `README.md`, `DESIGN.md` 40.10,
  `scripts/route-replay.py` (`route_h185`), `h185-tile-sound.sh` (untracked, as every hNN).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a user with uosc in blik's mpv folder loses nothing they rely on in tiles: the
  strip has no thumbnails, chapters or menus (said in h184's question, answered yes).
  **Would break if:** the media library organizer counts on uosc's line in its tiles; its
  handoff says the default moved and that `tile_ui = "uosc"` keeps it until T-477.
- **Assumed:** suite parts that test uosc's tile mode keep it by naming it; the full video run
  on testpc names the parts that relied on the old default.

## How to verify
`just test` (blik-core's config test reads "blik" from an empty config). The video suite on
testpc. `BLIK=... ROUTES=h185 python -I scripts/route-replay.py` (the script's steps and a
minimal route). The owner's h185-tile-sound.sh on the package (H-189).
