# 0256 - `--keys=mpv` on a video (T-195)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-247 (built); amends D-154's profile, closes D-246's row on it; DESIGN 15
- **Done when (TASKS T-195, agreed 2026-11-07):** the profile also edits `[keys.video]` (Esc
  `fullscreen_off`, Enter next, Delete unbound so mpv's DEL reaches the OSC), a unit test in
  input.rs and a headless check under `--keys=mpv`.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
a media library organizer opens blik with `--keys=mpv` so its lists answer mpv's keys (D-154). The profile was
laid over the viewer, grid and compare tables only, so on a video three of blik's own keys
stayed: Esc quit blik, Enter opened the grid and Delete trashed the file, against the
profile's rule that Esc never quits and against mpv, where Enter is the next file and DEL
toggles the on-screen controls. T-194's table found it (journal 0253); the owner ruled it in
(D-247).

The profile now has three video rows, and `apply_profile` lays the video table too. Every
other key on a video was mpv's already (D-180), so nothing else changes. The cost the owner
took: under `--keys=mpv`, Enter-to-grid and Delete-to-trash are gone on a video (F8 /
Shift+Enter still open the grid on a picture).

## Concepts explained
- **A profile is a list of (table, key, command) rows** laid over the keymap after the
  config's own tables. `"none"` removes a binding; on a video an unbound key is not blik's,
  so it goes to mpv (`Keymap::video_takes`).

## Key files walked
- `crates/blik-core/src/input.rs` - `MPV_PROFILE` (the three video rows), `apply_profile`
  (the video table in its loop), the unit test
  `mpv_profile_binds_mpv_keys_and_keeps_the_rest`.
- `scripts/video-test.py` - `mpvkeys_part` (in the default set).

## Measured
- `PARTS=mpvkeys just video-test` 3/3: Delete on a video reaches mpv (`blik: video key DEL`,
  the file stays); f fullscreens, Esc leaves fullscreen and blik runs on; Enter shows the
  next picture. Before this change the Esc check fails (Esc quit blik).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a media library organizer wants mpv's Enter (next) on its video lists. **Would break if:** a media library organizer
  binds Enter itself through the socket's `keybind`; that still wins (a controller's keybind
  comes after the profile, D-154). **DESIGN bet:** D-154, D-247.

## How to verify
- `PARTS=mpvkeys just video-test`; `cargo test -p blik-core mpv_profile`.

## The owner's package test (H-108, 2026-11-08)
- The installed package 0.6.71-1: `blik --version` CHECK ok; /usr/bin/blik sha256 e82bfc2d... is
  the binary the installed-test ran on (D-228). Tagged v0.6.71 (0a62df1).
- The clip alone (T-197): Up past the end, blik closes as fast as `mpv --no-config`: yes.
- `--keys=mpv` on a video (T-195): Esc leaves fullscreen and blik stays open: yes; Enter shows
  the next photo: yes. Notes: none.
