# 0488 - the manual (T-501)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-418
- **Done when:** `cargo test manual` fails on a setting, default, colour role, command, key or flag MANUAL.md lacks.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
README's keys and settings had grown into one list of 300 lines, written for whoever built the last feature: task
ids, test names, no order. The owner asked that everything be documented in a manual. MANUAL.md is that: 19
chapters by what a person wants to do, then every setting and every command as tables. README keeps what
blik is, how it is built, and its known limits.

A manual nobody checks is wrong within a release, so three tests hold it:
- each key of `KNOWN_TABLES` has a row in its table with the default the template has, and no row is a key blik
  does not read; each colour role has a row;
- chapter 16 is written from the commands and the default keys (`BLIK_WRITE_MANUAL=1 cargo test -p blik-core manual`
  writes it anew) and compared as text;
- each flag and command of `--help` is named.

## Key files walked
- `crates/blik-core/src/manual.rs` (tests only), `main.rs`'s `the_manual_names_every_flag_and_command_of_the_help`.
- `dist/PKGBUILD`: installed as `/usr/share/doc/blik/MANUAL.md`; the tarball is the tracked files, so the
  package's own `check()` runs the same tests.

## Assumptions + risks (the postmortem ledger)
- The prose of chapters 1 to 14 is held by nobody: a behaviour that changes without a new key, command or flag
  leaves it wrong. The journal step of such a change is where it has to be caught.
- **Assumed:** README's lines on single test parts (`PARTS=...`) are not missed; docs/working-rules.md "Tests" has them.

## How to verify
`cargo test manual`; read chapter 3 against `LOOK=strip,end just look-test`.
