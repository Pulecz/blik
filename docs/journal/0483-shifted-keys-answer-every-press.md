# 0483 - a sign typed with shift answers every press (T-492)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new
- **Done when:** look-test's new part `keys` fails on 0.6.145 (4 of its 10 checks) and passes on this build.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner pressed `:` soon after a theme change and nothing happened until the second or third press.
The theme had no part in it. egui, the window toolkit, keeps a set of held keys under the sign each one
types, and calls a press of a sign already in the set a repeat. `:` is shift and `;`. Let go of shift
first, as fast fingers do, and the release says `;`: the `:` is never taken out. The next `:` is then a
repeat, and blik ignores repeats for every command that is not made for holding (rightly: a held `:` would
flash the palette). One release in the other order cleared it, so it looked random.

`held_keys.rs` runs before egui reads the events. It keeps, for each key by its place on the keyboard, the
name of its press, and gives the release that name. `?`, `+`, `{` and `}` had the same fault.

Beside it: shift+1, the default for "copy to target 1", never worked on a US keyboard. egui has a name for
the `!` it types and none for the signs of 2 to 9, so only the 1 came in under its sign, which blik did
not know. It comes in as the digit now, like the others.

## Key files walked
- `crates/blik/src/held_keys.rs`; `App::raw_input_hook` in main.rs, eframe's hook before egui's pass.
- `egui-0.38.1/src/input_state/mod.rs`: `keys_down`, `repeat`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** every key event has a `physical_key`. One without is left as it is, so such a keyboard has
  the old fault and nothing worse.
- **Assumed:** a window that loses the focus gets no release; the memory is emptied then, as egui does.
- **Would break if:** egui changes what `repeat` means; the unit tests run its own input pass and say so.

## How to verify
`LOOK=keys just look-test`. By hand: `:` Esc `:` Esc, fast.
