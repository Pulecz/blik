# 0063 - shift+alt+s: shrink to a typed size

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-079 (T-042; amends D-070's "no prompt")
- **Done when:** shift+alt+s opens a prompt prefilled with `[batch] shrink_size`; Enter
  exports at the typed size (N or WxH), a bad value stays open with the reason, Esc
  cancels; alt+s unchanged; the owner tries it in H-19.

> Plain English for an owner who does not read Rust fluently.

## What + why
alt+s shrinks the marked images (else the shown one) to `[batch] shrink_size` with no
questions. The new shift+alt+s asks first. A small box opens with that size already typed.
Type `1600` for a 1600 px long edge, or `1920x1080` to fit inside a box, then press Enter.
The export then runs exactly like alt+s: same export folder, same history entry, same `u`.
A value like `big` keeps the box open and shows why ("size big: a number 1-65535"). Esc
or a click outside closes it. The owner ruled out a settings dialog: `[batch]` stays in the
config file. While the box is up, the keymap is paused, so typing digits does not fire the
cull keys.

## Key files walked
- `crates/blik-core/src/input.rs` - `Command::ShrinkPrompt` ("shrink_prompt"), bound
  alt+shift+s in viewer and grid.
- `crates/blik/src/main.rs` - `ShrinkPrompt`, `show_shrink_prompt`; the size grammar is
  `cli::dims`, the same as `blik shrink --size`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** pausing the keymap while a text field is open (as the tree's "new folder"
  prompt does) is enough. **Would break if:** a key reaches the command loop in the same
  frame the prompt opens - the H-19 run types digits into it.

## How to verify
- `make test` (input.rs: the binding in both modes, name round trip, no auto-repeat).
- Owner (H-19, 2026-10-07): `big` refused, `800` wrote one file of 800x601 - "correct".
