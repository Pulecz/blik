# 0252 - The video hint once per list, mpv's keys in `?` (T-128)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-245 (the hint once per list, `?` lists mpv's keys, `[video] hint`); amends D-180's
  hint; DESIGN 21
- **Done when (TASKS T-128, ruled 2026-11-07):** the owner's ruling is a D-row (D-245), then the
  code with a video-test check.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
H-76's note asked for a better one-line hint on a video ("perhaps appear more often or with ?").
The owner's ruling (H-77, 2026-11-07): "Once + ? video section in whole playlist, by default.
Configurable to be only under ? key." Three changes:

1. **Once per list, not once per session.** The hint that names mpv's keys showed on the first video
   blik played after it started, and never again. Now it shows on the first video of each list: a
   new folder, a file opened with Open, a list a socket sends (`loadfile ... replace`). Riffling
   through the same list shows it once. The line now ends "? lists them".
2. **`?` lists mpv's keys.** The help overlay showed only blik's own keys of the mode it was opened
   in. In a list that holds a video, on a picture of it too, it now ends with a section "on a video,
   mpv's keys": seek 5 s, seek 1 s exact (shift+arrows), seek 1 min, back to the start (Home),
   pause, mute, volume, one frame back / ahead, slower / faster, the A-B loop, then the right click
   and the wheel. The section lists only the keys that reach mpv: a key the user bound in
   `[keys.video]` is blik's and drops out of the section (swap m and ctrl+m as D-180 allows, and the
   mute row goes), and a digit is blik's while the cull is armed (9 then leaves the volume row).
3. **`[video] hint = "help"`** keeps the line off the screen; `?` still lists the keys. A wrong
   value warns at the start and keeps "once", as every choice in the config does.

The rule for which key is blik's on a video now lives in one place (`Keymap::video_takes`): the key
handler routes with it and the help lists with it, so the help cannot show a key that the handler
gives elsewhere.

## Concepts explained (Rust / egui)
- **A list-scoped flag.** `video_hint_shown` used to be set once for the whole run; it is now reset
  in `forget_list` (the one place every new folder or Open passes through, which already dropped the
  old list's caches) and in the socket's list replace, which does its own clearing.
- **Computed when `?` opens, drawn every frame.** Whether the list holds a video is a walk over the
  whole list (a file-name check per item), done once when `?` is pressed and kept in `help_video`;
  the section's rows are rebuilt from the key table each frame the help is up, which is eight rows.

## Key files walked
- `crates/blik-core/src/input.rs` - `MPV_VIDEO_KEYS`, `MPV_VIDEO_POINTER` (mpv 0.41's defaults,
  checked against /usr/share/doc/mpv/input.conf), `Keymap::video_takes`, `Keymap::mpv_video_keys`.
- `crates/blik-core/src/config.rs` and `default-config.toml` - `[video] hint`.
- `crates/blik/src/main.rs` - the hint (`blik: video hint` under `--verbose`), `help_video`, the
  section in `show_help`, `blik: help <mode>[, video section]` under `--verbose`; `video_key` asks
  `video_takes`.
- `crates/blik/src/ipc.rs` - the socket's replace resets the hint.
- `scripts/video-test.py` - `hint_part` (`PARTS=hint`).

## Measured
- `PARTS=hint just video-test` 5/5: the first video of a list shows the hint, its second video does
  not; `?` on a picture of that list prints `blik: help viewer, video section`; a list the socket
  replaces shows the hint again on its first video; `?` in a list of pictures only prints `blik:
  help viewer`; with `hint = "help"` no hint, and `?` on the video lists the section. 4 s.
- `PARTS=keys just video-test` 44/44 (the key routing through `video_takes`). `just test` 536 (the
  new `the_help_lists_the_mpv_keys_blik_does_not_take`, `video_hint_parses_defaults_and_warns`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** mpv's defaults are what a user's video keys do. **Would break if:** the user's own
  `~/.config/blik/mpv/input.conf` (or the media library organizer's profile, `--mpv-config`)
  rebinds them; the section then names mpv's defaults, not theirs. Its heading says "its defaults
  and input.conf" for that. **DESIGN bet:** D-245.
- **Assumed:** a hint per list is not too often. **Would break if:** a user who opens one-video
  folders one after another sees the line each time; `hint = "help"` is the way out.
- **Assumed:** a list of 100 000 files walks fast enough on a `?` press (one extension check each).
  **Would break if:** `?` lags on a huge list; then the flag would be kept up to date as the list
  changes instead.
- **Risk:** the text names m mute and ctrl+m mark, the defaults; a swapped config still reads the
  default names in the one line (the `?` section follows the config).

## How to verify
- `PARTS=hint just video-test` (the five checks).
- `cargo test -p blik-core the_help_lists` and `cargo test -p blik-core video_hint`.
- `blik --verbose FOLDER` with a picture and a clip: on the clip the line ends "? lists them"; `?`
  on the picture ends with "on a video, mpv's keys".
