# 0359 - `?` in words and the grid's cell size (T-305, T-307), 0.6.107

- **Date:** 2026-11-15
- **Commits:** (this) T-305
- **Tier:** 2 (each row's done-when ruled at the plan's start, D-324)
- **Decisions:** D-324 (this batch: two releases, the id dimmed after the phrase, the grid's
  keys, wheel and tiers); D-270 (the M rows after the S rows)
- **Done when:** each row's TASKS line as amended by D-324

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-272's audit (DESIGN 35.1) found `?` listing config ids where words would do (F4) and the
grid's cell at 160 px on every screen (F6). This entry grows by one part per row.

## T-305, `?` in words
- Each command now has a short phrase ("next picture", "two-page spreads on / off") and its
  config id follows it in dim grey, since rebinding a key in the config still needs the id
  (D-324). The phrase lives beside the id in blik-core's `Command::phrase()`, a `match` with
  no catch-all arm: a new command that says nothing fails the build, as `group()` already
  did.
- A unit test reads every command the config can name out of the config parser's own source
  (so no hand-kept list can fall behind) and checks each phrase: not empty, plain ASCII, at
  most 48 bytes, and not the same as another command's in its group.
- The groups used to be one table each, so the key column started at a different x in each
  group. Now one table holds every group (the group's name as a row of its own), so the keys
  line up from top to bottom.
- The scroll bar: egui's default bar floats and is invisible until the pointer is over it,
  so at 1280x720 nothing said the list goes on (F4's open point). The help's scroll area
  takes egui's `thin` style, whose bar shows at rest.
- `--verbose` says the layout once per opening, from a frame egui keeps (an area's first
  frame only measures): `blik: help 90 rows, key column at x=409, scroll bar shown` at
  1280x720. chrome-test checks one x and the bar (42/42, 35 launches in 15.8 s).

Measured: the help shot at 1280x720 shows the key column at one x, each phrase with its id,
and the bar at the right edge.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`include_str!` in a test:** the compiler pastes a file's text into the program, so the
  test can read the parser's `"name" => Command::X` arms as data. If someone adds a command
  to the parser, the test sees it without being told.

## Key files walked
- `crates/blik-core/src/input.rs`: `Command::phrase`, the test
  `every_command_has_its_own_phrase_in_its_group`.
- `crates/blik/src/main.rs`: `show_help`, the `help_said` field.
- `scripts/chrome-test.py`: the T-305 case.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a phrase of at most 48 bytes fits beside its id in the help at 1280x720.
  **Would break if:** a long phrase and a long id run past the modal's width; the modal
  grows to its content, and the shot shows the widest rows fit.
- **Assumed:** the rows keep the key table's order (by key). **Would break if:** the owner
  wants them by meaning; that is a new ruling, not this row.

## How to verify
- `cargo test -p blik-core --lib input::tests::every_command`
- `just chrome-test` (the T-305 case); `python -I scripts/ui-shots.py help`
