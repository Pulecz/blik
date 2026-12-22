# 0476 - tests that take their folders with them (T-489)

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none
- **Done when:** a run of `just test` and `just test-minimal` leaves as many `blik*` entries in /tmp as it found:
  646 before, 646 after.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Each run of the core tests left 28 folders in /tmp: one a test in three files, and one thumbnail cache.
Four days of runs and package builds had made 1899. A folder now belongs to its test and goes when the
test ends. A test that fails keeps its folder and names it, since what it wrote is the evidence.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Drop:** Rust runs a value's `drop` when it goes out of scope, on every way out of the function. A
  line at the end of a test does not run when an assert above it fails, and is easy to forget.
- **The last one turns off the light:** the thumbnail cache is one folder for the whole test program.
  Two tests write into it, maybe at once, so a counter behind a lock says who is last.

## Key files walked
- `crates/blik-core/src/testutil.rs` (`Scratch`, `CacheUser`); `scratch()` in `batch.rs`, `organize.rs`,
  `config.rs` and `thumb_cache.rs`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a new test that stores a thumbnail takes a `CacheUser`. **Would break if:** one forgets:
  one folder a run comes back; nothing fails.

## How to verify
`ls /tmp | grep -c ^blik` before and after `just test`.
