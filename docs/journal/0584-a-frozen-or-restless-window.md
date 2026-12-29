# 0584 - A frozen or restless window

- **Date:** 2026-12-29
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** none new
- **Done when:** each of the entries 15, 29, 30 and 33 of the read of 2026-12-27 is measured before and after, and 10,000
  marked files leave the list in under a second (T-623)

## What + why
Four places where the window stood still, or never rested. The numbers are of test builds on desktop.

| entry | what the window's thread did | test | before | now |
|---|---|---|---|---|
| 15 | planned the removal of 10,000 of 20,000 files | `tests/big_lists.rs` | 33,603 ms | 10 ms |
| 15 | took them out of the list, put them back | the same | 153 and 23 ms | 15 and 2 ms |
| 15 | 4,000 folders went away under it | the same | 6,905 ms | 99 ms |
| 15 | another program renamed 10,000 files, made 10,000 | the same | 285 and 370 ms | 67 and 253 ms |
| 15 | 10,000 of 20,000 hidden pictures went away | `thousands_of_hidden_pictures_follow_their_folder` | 10,008 ms | 21 ms |
| 15 | gave 3,000 pictures of one second their names | `thousands_of_one_second_are_named_at_once` | 3,776 ms | 37 ms |
| 29 | wrote every file of an undo itself (120 turned) | `ipc-test.py`, part `many` | still for 44 ms | 4 ms |
| 30 | drew without end beside a clipboard program | the same part | 201 frames a second | none |
| 33 | asked the disk for every file up to the named one | `the_named_file_is_found_without_asking_for_every_file` | each file | none; 2 for a RAW |

The live part measures what a user feels: a second connection asks blik for its pid without a break, and the longest answer
counts. On testpc, 0.8.3 (a release build) against a test build of now: 9,999 files trashed, still for 10.2 s, now for 70 ms.
Brought back: 4 ms, now 149 ms. 10,000 files that get one name: not done after 60 s, now after 0.36 s.

## The same mistake elsewhere
- **Entry 15:** "where is this id in the list" was asked once for each of many ids, in some fifteen places. The list has one
  function now that finds all of them in one walk, and one each to change, take out and put back many.
- A picture looked through its whole folder for the files that belong to it. The folder is sorted by name once.
- A sort by time or size asked the disk in every comparison. Now once for each file.
- The search for a free name began at 1 for every picture. Now it goes on where the last one for the same name ended.
- **The trash itself,** which nobody had reported: to learn which entry a file became, blik listed the whole trash before and
  after each file. The names there are counted (`a.jpg`, `a.jpg.2`), so the next one is known before, and the entry says
  whose it is. `tests/many_trashed.rs`: 4,000 files took 2,965 ms, now 831 ms. The live part's 9,999: 28.1 s, now 5.0 s.
- **Entry 29:** the undo and the redo of a crop, a save and an export wrote on the window's thread too. So did the look into
  each file before many are turned, and the copy that "open with" makes for another program. All of them have a worker now.
- **Entry 30:** the copy of a picture to the clipboard waited the same way.

**A fault of the step before last,** found by GitHub's Mac: there the temporary folder lies below a linked folder. When many
marked pictures were turned, a file listed twice, once by its name and once by a link, was turned twice there. A link higher
up in the path did it, on Linux too. The test goes through such a folder now.

## Concepts explained (Rust / Wayland / GPU / terminal)
**Each with each.** To find one name in a list of 20,000 takes 20,000 looks. To do it for 10,000 names takes 200 million. A
set (`HashSet`) finds a name in one look, whatever its size. So: put the names into a set first, then walk over the list once.

**What a worker sends back.** The undo's worker may not touch the window's data. It sends a closure, a piece of code with its
results inside, and the window runs it when the files are done (`Landing` in `edits.rs`).

**Asking for a frame.** egui draws when something asks for a frame. A check that asks for the next frame until its answer is
there draws without end. Now the worker asks for one frame, when it has the answer.

## Key files walked
- `crates/blik-core/src/playlist.rs` - `those`, `with_files`, `weave` - many at once.
- `crates/blik-core/src/cull.rs` - `plan`, `with_theirs` - what the window does, what the worker does.
- `crates/blik/src/app/edits.rs` - `undo_on_worker`, `poll_undo`.
- `crates/blik/src/app/args.rs` - `place_of`.
- `crates/blik-core/src/fileops.rs` - `next_note`, `notes_of` - which entry of the trash.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nobody changes the marked files between the plan and the worker's look for what belongs to them. **Would break
  if:** a sidecar is renamed in that moment: it stays behind, as it did when it was renamed a moment earlier.
- While an undo writes, no other action on files starts, and a quit waits for it. Both say how far it is.
- **Changed:** `copy = true` in `[open_with]` shows the copy a moment after the key, not in the same frame.
- **Assumed:** the `trash` crate goes on counting names as it does. **Would break if:** it does not: the test above fails.
- **Open:** on Windows the bin's names are drawn by lot, so there the whole bin is still listed twice for each file (T-626).
- **Not measured:** a network disk. There each question costs far more, so the gain is larger.

## How to verify
`just test`; `IPC=many python -I scripts/ipc-test.py`.

## Rust KB feedback
A call that finds one id in a list is harmless until it stands in a loop over many ids. Offer the call for many first.

## GUI KB feedback
A window that waits for a worker by asking for the next frame draws without end. The worker wakes the window.
