# 0477 - a + typed with shift is the + the keys name (T-491)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none; D-154 is the same rule for < and >
- **Done when:** a unit test over the viewer, the compare view, the grid and the collage; the look suite presses it
  on a real window.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The key list says `+` zooms in. On a US keyboard one types `+` as shift and `=`, and blik answered
"unbound: shift+plus": the key it was told about had a shift on it, and no such binding exists. The
`=` key and the keypad worked, so it went unseen since the first keymap. The replay of an owner test
that says "press +" found it.

A shifted `+` with no binding of its own now means `+`. A config that binds `shift+plus` keeps it.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A key and a character are two things:** the toolkit reports the key by the character it types, but
  still says that shift was down. For letters that is wanted (`shift+g` is not `g`). For a character
  that needs shift on one keyboard and not on another, the shift says nothing.

## Key files walked
- `crates/blik-core/src/input.rs` (`Keymap::lookup`, `bound`); `scripts/look-test.py` (`zoom`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no other bound character has this problem: `?`, `:`, `{`, `}` drop their shift where the
  keys are read, `<` and `>` come from the typed text, and the rest of the default keys are unshifted.

## How to verify
`cargo test -p blik-core a_plus_typed`; `LOOK=zoom python -I scripts/look-test.py`.
