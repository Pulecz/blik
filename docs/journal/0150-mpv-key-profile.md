# 0150 - T-080: the mpv key profile, `--keys=mpv`, for lists the media library organizer opens

- **Date:** 2026-10-13
- **Commits:** this commit
- **Tier:** 2 (a launch flag, a key profile, one new command)
- **Decisions:** D-154 (H-67 ruled "where it shows")
- **Tag:** v0.6.37 (after H-68)
- **Done when:** (TASKS T-080) the flag and the profile in blik-core's keymap with unit
  tests, the `?` help shows the profile, a headless IPC test presses the profile's keys and
  reads playlist-pos / pause / fullscreen back, a release, and the media library organizer's
  reply handoff with the version.

> Plain English for an owner who does not read Rust fluently.

## What + why
The media library organizer opens a list of pictures in blik and a list of videos in mpv. In
the organizer you asked for one set of hands for both: "blik needs specific keyset for [the
media library organizer], similar to mpv profiles". H-67's answer, "where it shows", is the
rule:
- a key whose mpv action shows on a picture does that action in blik;
- a key mpv spends on video, audio or subtitles keeps blik's own action. The media library
  organizer starts blik with `--keys=mpv`. It must check `blik --version` first, because an
  older blik refuses the flag.

What the profile changes, and only that:
- **Moving through the list:** `>` and Enter next, `<` previous, Shift+Home / Shift+End
  first and last.
- **Fullscreen:** f toggles it. Esc leaves fullscreen and never quits.
- **Pause and quit:** Space pauses (the slideshow and an animation together, D-138). Shift+Q
  and Ctrl+W quit, Shift+I shows the info.
- **Zoom and pan:** Alt+arrows pan in mpv's direction, Alt++ / Alt+- zoom, Alt+Backspace
  fits.
- **Other keys:** F8 opens the grid. Delete does nothing. Compare's pane link moves to
  Ctrl+D, because the media library organizer's Shift+D wins there.
- **Everything else** (r rotate, d compare, w collage, the arrows, ...) stays blik's.

## Concepts explained
- **A profile is config lines.** The profile is written as the same `chord = command` lines
  a user puts under `[keys.viewer]` (`MPV_PROFILE` in `input.rs`). It goes through the same
  parser (`Keymap::apply_table`), so a typo in it fails a unit test instead of shipping;
  `"none"` unbinds, as in the config.
- **Order matters.** The first GUI start writes the full default key tables into config.toml
  (D-124). A profile applied before the config would be undone by those lines. So the order
  is: 1. the defaults; 2. the config; 3. the profile; 4. a controller's `keybind`, which
  wins in every view (T-063).
- **`<` and `>` come from text, not keys.** egui has no key for them. On a US layout `>` is
  Shift+Period. On a layout with the extra ISO key next to left Shift, no key event comes at
  all, only the typed character. blik now reads `<` and `>` from the typed text. It drops
  the Shift+Comma / Shift+Period key event of the same press, so one press never counts
  twice and never prints an "unbound key" line.
- **`fullscreen_off`** is the one new command: it leaves fullscreen, and does nothing in a
  window. mpv's Esc does the same.

## Key files walked
- `crates/blik-core/src/input.rs`:
  - `KeyProfile`;
  - `MPV_PROFILE`;
  - `Keymap::apply_profile`;
  - `Command::FullscreenOff`;
  - the tests `mpv_profile_binds_mpv_keys_and_keeps_the_rest` and `key_profile_names`.
- `crates/blik/src/main.rs`:
  - the `--keys` flag and `key_profile()`, applied right after the config loads;
  - the `fullscreen_off` handler;
  - the text-based `<` / `>` in the chord list.
- `scripts/ipc-test.py`:
  - window K (`--keys=mpv`) gets `>`, Enter, `<`, Space twice, f, Esc twice, Delete,
    Alt+Backspace and q from the virtual keyboard, and reads `playlist-pos`, `pause` and
    sway's fullscreen state back;
  - window L (no flag) checks that Enter still opens the grid;
  - `--keys=vim` is refused.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the typed text carries `<` and `>` on every layout the owner uses. **Would
  break if:** an input method swallows them (none in use). **DESIGN bet:** D-154.
- **Assumed:** a user's own `[keys.viewer]` lines are blik keys, not mpv keys, so the
  profile overriding them is right. **Would break if:** someone wants a custom mpv-profile
  key; a `[keys.profile.mpv]` table would be the answer, not built.
- **Assumed:** Alt+arrows reach blik. **Would break if:** a sway binding takes Alt+arrows
  first; the owner's test (h68) shows it.

## How to verify
```
just ipc-test          # 138 checks, window K and L are T-080's
cargo test -p blik-core mpv_profile
```
The owner's package test: h68.sh (TODO_human H-68).

## The owner's test (H-68, 2026-10-13)
Passed, on the 0.6.37 package:
- the headless checks against the installed blik: chrome-test 32/32, dialog-test 29/29,
  ipc-test 138/138;
- the profile's keys by hand: "y", 18 pictures shown, no photo left the folder. The owner's
  note was about h68.sh, not blik. The script promised that "the bottom line names each"
  picture, but no chrome mode draws that. The script set no chrome, so the owner was in
  minimal, which has no bars ("a tooltip? I was in minimal chroma"). The GUI KB's lesson on
  replaying owner-test routes got this Battlefield (gui_lessons_learned b338fae). Follow-ups
  the owner asked for the same day (D-155): Shift+Enter opens the grid too, besides F8.
  mpv_tweaking will look for an mpv grid plugin that matches blik's grid.

## GUI KB feedback
- A candidate house-style point: an app a controller drives can take the controller's
  player's keys as a named profile, "where it shows" (blik D-154). It is opt-in by a flag,
  and the app's own keys stay on the rest.
- A toolkit note, not a shipped bug: egui 0.36 has no `Key` for `<` or `>`, and an ISO
  layout's `<>` key sends no key event at all. Read them from `Event::Text`, and drop the
  Shift+Comma / Period key event of the same press.
