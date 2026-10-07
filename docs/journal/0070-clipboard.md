# 0070 - ctrl+c copies the picture, ctrl+shift+c its path

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-081 (refines D-041); T-008
- **Tag:** v0.6.13 -> cd2c42f (owner package test H-20, 2026-10-07)
- **Done when:** ctrl+c pipes the shown file's bytes with its MIME type into `[clipboard]
  image_command`, ctrl+shift+c its path into `text_command`; no shell; a missing tool or a
  failing run shows in the status line; argv + MIME + run tests; the owner pastes in H-20.

> Plain English for an owner who does not read Rust fluently.

## What + why
A v1.0 table stake (D-041): copy what you are looking at. ctrl+c (viewer and grid) reads the
current file and pipes its own bytes into `wl-copy --type image/jpeg`. The type comes from
the file's bytes, not its name. Paste into a chat, a mail or GIMP and you get the original
file, not a re-encode. ctrl+shift+c copies the path as text instead. Both commands are
configurable argv lists, run directly without a shell: `[clipboard] image_command =
["wl-copy", "--type", "{mime}"]`, `text_command = ["wl-copy"]`. X11 users set `xclip
-selection clipboard -t {mime}`. The status line says "copying ...", then "copied P1.JPG
(image/jpeg, 5.4 MiB) to the clipboard", or the reason it failed: "cannot run wl-copy: ...
(install it or set [clipboard])", or "wl-copy failed (exit status: 1)" when there is no
Wayland display.

Two traps found on the way:
- egui turns ctrl+c into a "Copy" event and sends no key for it, so a ctrl+c binding would
  never fire. blik maps that event back to the ctrl+c / ctrl+shift+c chord.
- `wl-copy` leaves a background copy of itself running to serve the clipboard. If blik
  read its output, the pipe would never close. Output goes nowhere, and only the exit code
  of the first process counts.

## Key files walked
- `crates/blik-core/src/clipboard.rs` - `argv`, `mime_of`, `copy`.
- `crates/blik/src/main.rs` - `copy_to_clipboard`, the result poll, the Copy-event mapping.
- `crates/blik-core/src/config.rs` - `argv_from_toml`, `[clipboard]`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** pasting the original file bytes is what targets want. **Would break if:** an
  app only takes image/png - the owner then sets `image_command` to convert, or a later
  option re-encodes to PNG.

## How to verify
- `make test` (clipboard.rs argv / MIME / run tests, config.rs
  `clipboard_commands_parse_and_fall_back`).
- Owner (H-20, 2026-10-07): ctrl+c pasted the photo, ctrl+shift+c the path - "works".
  namcap on the built package: the four known warnings only. Tag v0.6.13 -> cd2c42f.
