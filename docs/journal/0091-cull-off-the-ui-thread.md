# 0091 - File work off the window's thread (T-049, audit F2)

- **Date:** 2026-10-08
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-107 (new), D-019, D-061, D-091
- **Done when:** a 50-file cross-device move keeps the window responsive (frame stamps), undo
  still exact, tests for the in-flight refusal

> Plain English for an owner who does not read Rust fluently.

## What + why
The audit (journal 0090, F2) found that a cull move, copy or trash ran inside the key press.
On one drive a move is a rename and takes microseconds. To another drive it is a full copy,
and the window stopped drawing until the last byte landed. `--selftest-cull` now measures
this: undoing a 50 x 2 MB move from tmpfs back to the ext4 disk took 2.5 s. Before this
change, the window would have been frozen for that time.

Now every cull op runs on a worker thread:
- the digit moves and copies, Delete and shift+Delete;
- a drag onto a tree folder;
- the undo (`u`) and redo (`U`) of each.

ctrl+c's file read and a single rotate / flip / crop write (with its fsync, F4) run on workers
too. The window keeps drawing, the status line counts ("moving 12/50 ..."), and the list
changes when the result lands.

While such a run is in flight, blik refuses everything else that writes files or replaces the
list (D-107), with "still moving 12/50 ... - wait for it to finish":
- the cull keys, undo and redo;
- rotate / flip / crop writes, the bulk rotate, and exports;
- open with, opening another folder, and dropped files.

Viewing, riffling, zoom, marks and the grid stay live. q and the window's close button wait:
blik closes when the run lands. Quitting at once could cut a cross-drive copy in half. The
reverse holds too: a cull key during a bulk rotate or an export is refused, because those
read the files a move would take away.

## Concepts explained
- **Plan / run / apply.** `cull.rs` used to do everything in one loop: look up the item, move
  the file, remove the item from the list. It is now three steps.
  - **plan** (on the window's thread) reads the list and writes down what to do.
  - **run** (on any thread) does only the file work. It cannot reach the list.
  - **apply** (back on the window's thread) removes or reinserts the items by their id.

  Removing by id is why riffling during a move is safe: the cursor may be elsewhere by then,
  but the id still names the right image. The old one-call functions (`send_to_dir`,
  `trash_ids`, `undo_op`, `redo`) are now plan + run + apply in a row, so every older test and
  `--selftest-cull` check exercises the new code unchanged.
- **`Send`.** Rust lets a value move to another thread only if its type is `Send`. `CullJob`
  holds only paths, ids and records; the compiler checks this when it builds `std::thread::spawn`.
- **One slot per kind of run.** `cull` and `edit_run` are `Option`s in the app. `disk_busy`
  is the single gate every file-writing entry point asks first, so a new entry point needs only
  one line.

## Key files walked
- `crates/blik-core/src/cull.rs`:
  - `CullJob` / `CullDone`;
  - `plan_trash`, `plan_targets`, `plan_send`, `plan_undo`, `plan_redo`;
  - `CullJob::run` (the `run_*` functions);
  - `apply`.

  The undo split is `restore_files` (disk) and `reinsert_batch` (list). The landing index
  rule (original index minus the failures below it) is unchanged.
- `crates/blik/src/main.rs`:
  - `CullRun` / `run_cull` / `poll_cull` / `land_cull`: the worker and the landing. The landing
    keeps the history rules of D-061: a partial undo stays on top, and a redo keeps its chain.
  - `EditRun` / `run_edit` / `poll_edit`: one write-back. The landing removes only the
    rotation now in the file, so a rotation pressed meanwhile stays.
  - `disk_busy`, `batch_busy`, `wait_before_quit`: the gates.
  - `copy_to_clipboard`: the read moved into the helper thread.
  - `run_selftest_cull`: the cross-device section; `selftest_run_async`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nothing else changes the list while a run is in flight; folder switches and
  dropped files are refused. **Would break if:** a new list-replacing entry point skips
  `disk_busy`. Then apply removes nothing from the new list (by id), and an undo record could
  be attached to the wrong folder. **DESIGN bet:** D-107.
- **Assumed:** undo and redo of edits and exports stay on the window's thread. The trash is per
  drive, so an edit undo is a rename back from the trash on the same drive, and an export undo
  deletes files. **Would break if:** the trash lands on another drive (the home trash for a
  file on a mount without `.Trash-<uid>`). Then that undo copies, and it is the next candidate
  for a worker. UNVERIFIED: not measured.
- **Assumed:** a worker that dies (a panic in the file code) leaves the files where it got
  them. **Would break if:** it dies mid-batch. The list may then name moved files; the status
  line says "reopen the folder". F1's guards cover the decoders, not the file ops.
- **Assumed:** a same-drive move landing one frame later is not visible. **Would break if:** a
  slow frame makes the slide-out lag. The `--verbose` stamp shows it.

## How to verify
- `just test`:
  - `cull::tests::a_job_runs_on_another_thread_while_the_user_riffles`: the move runs on a
    thread, the cursor moves meanwhile, apply removes by id, and the undo comes back in place;
  - `a_job_ticks_once_per_image_and_counts_trash_and_copy_verbs`;
  - every older cull test, now through plan + run + apply.
- `scripts/gen_cull_sandbox.sh target/cull-sandbox 12 && blik --selftest-cull target/cull-sandbox`:
  - the new section moves 50 x 2 MB files from the sandbox (ext4) to the temp dir (tmpfs) on a
    worker while the main thread polls every 5 ms, then undoes;
  - 2026-10-08: move 67 ms, undo 2521 ms, the longest polling gap 7.9 ms, every file byte for
    byte, PASS.
- In the window: `blik --verbose` prints `blik: cull moving 50: <ms> ms, longest frame <ms> ms`
  when a run lands.
- GUI proof (2026-10-08, on the owner's go; release build, fullscreen on DP-1, scratch XDG dirs,
  focus guard before every uinput key):
  - Setup: 50 synthetic noise PNGs (216 MB) in target/ (ext4), slot 1 = /tmp (tmpfs). The
    script marked all 50 and pressed c, 1, then u, then q.
  - Move: 55 ms, longest frame 0.5 ms. Undo (a full copy back to ext4): 741 ms, longest
    frame 0.2 ms.
  - Before this change, those 741 ms were one frozen frame.
  - Bin 50 and inbox 0 after the move; every file back byte for byte and the bin empty after
    the undo. PASS.
- Owner test on the package: H-30 PASS on 0.6.23. The numbers are in journal 0092. The 0.6.22
  run found the rotate-undo bytes that D-108 fixed.
