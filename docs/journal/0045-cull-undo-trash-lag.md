# 0045 - Undo after Delete froze blik for seconds: cull now restores by trash id

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-019 (unchanged: an occupied original still refuses), D-053 (the same
  trash-id approach as edit undo)
- **Tag:** v0.6.3 (2ba7209; v0.6.2 tagged on 52448d9 the same day)
- **Done when:** one `u` after Delete brings back the image and its sidecars without a
  visible pause; measured before and after on an isolated trash.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner, testing 0.6.2: "delete to trash has issue when first press of `u` does nothing,
then I have to press u multiple times or there is a delay". The cause: cull undo found each
trashed file again by asking the `trash` library for the list of EVERY item in every trash
on the machine, then picking the newest one with the right path - once for the image and
once more for each companion (the `.json`). That listing costs 0.7-2.2 s here (journal
0043), and it ran on the thread that draws the window, so blik froze and the key looked
ignored.

Edit undo (0.6.2) had already solved this: when a file goes to the trash, blik notes which
trash entry it became (the `.trashinfo` file that appeared), and undo puts exactly that
entry back - no listing. That code moved from `edit_undo` into `fileops` (`trash_with_id`,
`restore_trashed`), and cull now uses it for the image and every companion. If an entry ever
cannot be identified, undo falls back to the old (slow but correct) search.

Measured with the same image + `.json` pair against an isolated trash: one undo took 1.51 s
before and 50 microseconds after. Delete itself got two folder reads per file
(milliseconds).

## Key files walked
- `crates/blik-core/src/fileops.rs` - `trash_with_id`, `restore_trashed`.
- `crates/blik-core/src/cull.rs` - `TrashEntry` (ids), `restore_from_trash`, `undo_last`.
- `crates/blik-core/src/edit_undo.rs` - `SystemTrash` now calls fileops.
- `crates/blik-core/tests/cull_undo_system_trash.rs` (NEW) - the real trash, isolated.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the trash item naming read from the crate's source (journal 0043) holds for
  cull too. **Would break if:** the naming changes - then ids come back `None` and undo
  falls back to the listing: slow again, never wrong. **DESIGN bet:** D-053.
- **Assumed:** the freeze, not a lost key, explains "press u multiple times". **Would break
  if:** the owner still sees a dead first press on 0.6.3 - then the key path itself needs a
  look (TODO_human H-10 asks exactly that). **DESIGN bet:** D-021.

## How to verify
- `cargo test -p blik-core --test cull_undo_system_trash -- --nocapture` prints the undo
  time; `--selftest-cull` on a generated sandbox PASS.
- Package test (H-10): Delete an image that has a `.json` sidecar, press `u` once - both are
  back at once.

## Owner's package test (2026-10-07, TODO_human H-10)
One `u` after Delete brings the image and its `.json` back with no pause; namcap shows only
the expected W: lines. Tagged v0.6.2 (52448d9) and v0.6.3 (2ba7209). The owner then asked
for a longer undo history ("move two images by accident and undo only works on last one") -
journal 0047.
