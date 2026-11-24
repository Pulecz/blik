# 0379 - the shipped annotation examples edit a copy (T-335)

- **Date:** 2026-11-24
- **Commits:** this entry's commit
- **Tier:** 2 (a template change and a suite case past tier 1's line bound)
- **Decisions:** D-089 (`copy = true`), D-341
- **Done when:** the example in default-config.toml and the README is a `copy = true` entry; a
  headless check with a stand-in program that the copy is made, shown after its save, and
  listed beside the original.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Brainstorm idea 9 asked for "annotate a copy". Most of it existed since T-021: an
`[open_with]` entry written as `{ command = [...], copy = true }` gets `<name> (edit).<ext>`
beside the picture, the copy joins the list right after it, and blik reloads it when the
program saves. What was wrong was the example: the shipped satty and swappy lines wrote their
output back over the original. Both are `copy = true` entries now, and README says what such
an entry does. No blik code changed.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A stand-in editor.** The suite cannot run satty headless, so a two-line `sh` script plays
  the editor: it blocks reading a FIFO (a named pipe), and when the test writes a line into
  it, the script copies a prepared square picture over its file. The test decides the moment
  of the save, so it waits on events (the copy on disk, the list count, the drawn shape)
  and never on a fixed sleep.
- **Why the drawn shape.** blik prints its "showing" line on a picture's first show only; a
  reload of the same item prints none. The saved picture is square where the original is 3:2,
  so the `--verbose` "picture drawn" line (journal 0378) proves the new pixels reached the
  screen.

## Key files walked
- `crates/blik-core/default-config.toml` - the `[open_with]` comment and its two examples.
- `scripts/chrome-test.py` - the open-with case: the copy made and shown at position 1, the
  save drawn square with the original untouched, the list read over the socket.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** satty and swappy accept the same output path as their input path when that path
  is the copy. **Would break if:** either refuses to overwrite its input; the copy would stay
  as it was made. **DESIGN bet:** D-089. **Broken for JPEG (found 2026-11-24, at the
  release):** satty saves PNG only and refuses a `.jpg` output, so the example works on PNG
  pictures alone; a PNG edit copy for JPEGs is T-356, and T-335 waits on it.

## How to verify
- A release build, then `python -I scripts/chrome-test.py`: 63/63 PASS, among them "e with
  copy = true makes 1 (edit).png and shows it next to 1.png", "the stand-in's save is shown"
  and "the copy is listed right after its original".
