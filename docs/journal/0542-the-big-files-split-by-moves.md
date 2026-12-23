# 0542 - The big files split, by moves alone (T-531, D-445)

- **Date:** 2026-12-23
- **Commits:** the proof script and the suites' picker first, then one a file
- **Tier:** 2
- **Decisions:** D-445

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Five files held 31,700 lines. A reader who opens `main.rs` met 12,600 lines and no hint where anything is. This half of the
split only moves whole functions into files named after what they do. No function's text changes, so nothing can behave
otherwise.

That claim is checked, not believed. `scripts/moved-only.py BASE` compares every function before and after: spaces, line ends
and `pub(crate)` apart, the text has to be the same. It names every function that is changed, new or gone, and every line
outside functions that got lost.

**Why `pub(crate)` appears.** In Rust a function without `pub` is seen only in its own file and the files below it. A
function that moved out and is called from elsewhere needs the word; it is still invisible outside the program.

**The suites' picker.** A release runs only the test suites whose files changed. The picker knows the old names, so it now
counts a file that came out of a big one as that one.

**`input.rs`** (3,987 lines): `input/command.rs` 1,694 (what can be done), `input/key.rs` 380 (how a key is written),
`input/keymap.rs` 1,927 (which key does what). `input.rs` keeps 23 lines that name them, so every old path holds.
