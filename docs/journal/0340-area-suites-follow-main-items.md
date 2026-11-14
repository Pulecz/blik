# 0340 - The area suites follow main.rs's items that name them (T-288)

- **Date:** 2026-11-14
- **Commits:** (this) video-test.py's word-aware rule B, its ITEMS mode, installed-test.sh's pick
- **Tier:** 2 (scripts only; over tier 1's size bound)
- **Decisions:** none new (D-258's pick by area, D-289's rule B by item, extended)
- **Done when:** T-288's row: a main.rs item that names a suite's word picks that suite, an item
  that names none leaves it skipped; shown on two real ranges, and SELFTEST holds a case of each

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
A release runs a headless suite only when its area changed since the last tag (D-258). For the
plugin, ipc, compare and collage suites, the area was a list of files. 0.6.99's fix was a single
line in main.rs, gated on the collage, and the pick skipped the collage suite. That release had
to force the suite by hand.

The video suite already solved this for main.rs (D-289, "rule B"). It reads each changed line's
enclosing item (a function, a match arm, a statement) and asks whether that item names video.
The same reader now takes any word list, and installed-test.sh asks it for each suite whose files
did not change:
- collage: `collage`;
- compare: `compare`;
- ipc: `ipc` or `socket`;
- plugin: `plugin` or `wasm`.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **An item, not a line:** a changed line counts by the code around it. D-317's line sits in a
  158-line statement, and that statement names both the collage and the plugins. So on
  v0.6.98..v0.6.99 both suites run. The plugin suite's extra run costs one lane, under a minute.
- **A wrong call stops the pick:** the new mode exits 0 (an item names the word), 1 (none does)
  or 2 (a wrong call). On 2, installed-test.sh stops with a CHECK FAIL instead of skipping.

## Key files walked
- `scripts/video-test.py` - `touched_items` with a `words` pattern, `SUITE_WORDS`, `file_items`,
  `items_main` (the `ITEMS=WORD SINCE=REV [UNTIL=REV]` mode), two new SELFTEST cases.
- `scripts/installed-test.sh` - `main_items`, asked after the file check.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a suite's word appears in the code it tests. **Would break if:** a main.rs change
  affects a suite under another name (a compare pairs item that says `pair`, never `compare`).
  Then that suite is skipped as before, and a release can still force it with `SUITES`.
  **DESIGN bet:** D-258.

## How to verify
- `SELFTEST=1 python -I scripts/video-test.py`: 20 PASS.
- `ITEMS=collage SINCE=v0.6.98 UNTIL=v0.6.99 python -I scripts/video-test.py crates/blik/src/main.rs`
  names the D-317 statement; `SINCE=v0.6.95 UNTIL=v0.6.96` names none.
- `DRY=1 sh scripts/installed-test.sh /usr/bin/blik` (0.6.99 installed, so since v0.6.98): "collage
  part: runs (main.rs since v0.6.98 names collage: ...)".
