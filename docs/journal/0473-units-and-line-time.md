# 0473 - one form for sizes, times and counts; a status line stays by its length (T-446, T-451, T-453)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-409; H-59 (a line fades), D-150 (the plate)
- **Done when:** one module writes every size and time of blik's window, its tests cover the
  forms; a counting plate keeps its width; a unit test on the fade's formula; a 300-character value is cut.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Three small things about blik's words. (1) A file's size was written by two functions, and the one
behind `--dupes` called 1024-based units "MB", which means something else; one module
(`units.rs`) writes sizes, times and counts now. (2) A line that counts ("9 / 120", then "10 /
120") grew by a letter and its plate with it; the number is padded to the total's width. (3) A status
line stayed 5 seconds whether it said two words or twenty. It stays as long as it takes to read:
a quarter of a second a word and half a second more, 1.5 s at least.

A lens name in a photo can be any length. It is cut at 200 characters before blik lays it out.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **MiB and MB:** 1 MiB is 1024 x 1024 bytes, 1 MB is 1 000 000. blik counts in the first and says so.
- **Characters, not bytes:** an accented letter takes two bytes or more; cutting at byte 200 could
  split one, which Rust answers with a crash. `char_indices` counts whole characters.

## Key files walked
- `crates/blik-core/src/units.rs` (`bytes`, `clock`, `count`, `value`); `stats.rs` (`info_line`);
  `crates/blik/src/main.rs` (`stays_for`, `fade_left`, `settle_status`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 240 words a minute is a fair reading speed for a line that also gives a key ("u
  undoes"). **Would break if:** the owner misses lines; the numbers are in `stays_for`.
- The command line's own sizes (`--stats`, `--check`, `--shrink`) stay in MB of 1 000 000: they are
  read by scripts.

## How to verify
`cargo test -p blik-core units`, `cargo test -p blik information_line`.
