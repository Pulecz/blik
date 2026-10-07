# 0090 - T-030 pre-v1.0 audit: findings and fixes

- **Date:** 2026-10-08
- **Commits:** eac9cb1 (part 1: F1, F3, F4 fixed, F2 filed); this commit (part 2: F5 fixed)
- **Tier:** 2
- **Decisions:** D-063 (the audit runs before the full bench), D-019 (never overwrite)
- **Done when:** findings list with evidence, each fixed or a TASKS row - before T-022.

> Plain English for an owner who does not read Rust fluently.

## Method
The audit is a set of passes, each a question asked of the whole code, plus deep reads where
a pass pointed. The helper scripts lived in the session's scratch directory and are not kept:
- **Panic paths:** every `unwrap`, `expect`, `panic!`, `unreachable!` outside tests (146
  lines, mostly lock unwraps), and what a panic would do to the thread it hits.
- **Swallowed errors:** every discarded result of a file or process operation (`let _ =`,
  `.ok();`). All of them are best-effort cleanups next to an error that is reported, or a
  step whose failure the next step reports. No finding.
- **Config strictness:** every key the parser reads is listed as known, and the reverse; every
  listed key is in default-config.toml. Clean.
- **Flags:** every flag in the usage texts is parsed, and every parsed flag is documented.
  Clean.
- **File operations (D-019):** fileops.rs, edit_undo.rs and the trash paths, read line by
  line.
- **UI-thread blocking:** file and process calls in the GUI crate.

## Findings
- **F1 - a decoder panic stopped the viewer for good.** FIXED.
  - Evidence: `prefetch::decode_entry` and the thumbnail worker call `decode()` without
    `catch_unwind`. `check.rs:100` already wraps decoders, because "A panic inside a decoder
    counts as damage".
  - A panic in the prefetch worker thread ends that thread, so every later image stays
    "loading" until restart. In `blik shrink` a panic in one scoped worker ended the whole run.
  - UNVERIFIED: no file that actually crashes a decoder was found; the hole is in the code
    path.
  - Fix: `decode_bytes` runs the decoders through `decode::guarded`, so a panic becomes "the
    decoder crashed on it (...)" for that file. `batch::process` guards the encoders too.
  - Test: `a_panicking_decoder_becomes_an_error`.
- **F2 - cull moves, copies and trash run on the UI thread.** FILED as T-049; fixed in
  journal 0091 (D-107).
  - Evidence: `main.rs` calls `cull::send_to_dir` / `send_targets` / `trash_targets` directly
    in key handling.
  - On one filesystem a move is a rename (microseconds). Across filesystems it is a full copy,
    so 50 marked 16 MP photos moved to another drive freeze the window for seconds.
  - `ctrl+c` reads the whole file on the UI thread as well.
  - Not fixed here: moving the cull onto a worker changes the undo / list update flow, which
    needs its own change and test.
- **F3 - D-019 had two check-then-act windows.** FIXED.
  - Evidence:
    - `fileops::move_into` checked a free name (`unique_dest`), then called `rename`, which
      REPLACES a file that appears in between;
    - `copy_no_partial` used `std::fs::copy`, which truncates an existing destination, and on
      failure deleted `dest`, which could then be someone else's file;
    - `move_back` had the same check-then-rename window.
  - The organize commands already had the race-free way (`rename_noclobber`: a hard link plus
    unlink).
  - Fix: one `move_noclobber` (hard link + unlink; across filesystems a create-new copy; check
    then rename only on FAT / exFAT, which have no hard links) behind `move_into`, `move_back`
    and `rename_noclobber`. Copies CREATE their destination (`copy_new`), and a taken name moves
    on to the next one.
  - Side effects: a cross-device move now keeps the mtime and the permissions.
  - Test: `copy_and_move_never_replace_a_file_that_appeared`.
- **F4 - an edit write-back was not crash-safe.** FIXED.
  - Evidence: `edit_undo::write_tmp` wrote `<name>.blik-tmp` with `std::fs::write` (no fsync),
    then renamed it over the original.
  - After a power cut right after the rename, some filesystems (exFAT camera cards, ext4
    without its rename heuristic) can hold an EMPTY file where the photo was. With `[edit] undo
    = "memory"` or `"off"` there is no other copy.
  - `std::fs::write` also silently replaced a leftover tmp of that name.
  - Fix: the tmp is created new and synced before the rename; a leftover tmp is refused and
    kept.
  - Test: `a_leftover_tmp_is_refused_and_kept`.

## Part 2 (history, cull undo, organize, state files)
- **F5 - undoing a cull copy permanently deleted a copy changed since.** FIXED. This was the
  worst one.
  - Evidence: `cull::undo_op`'s `Copied` branch called `fileops::permanent_delete` on every
    copy it had made, without looking at it.
  - With the 100-deep history (D-061), `u` pressed a few times can reach an old copy op. A
    photo retouched in the bin since then was deleted for good, not to the trash.
  - The GUI export undo (D-070) already kept a changed file ("may be someone's work now").
  - Fix: `CullOp::Copied` records each copy's size + mtime as written. Undo deletes only an
    unchanged copy; a changed one is kept, named in the status line, and not retried.
  - Test: `copy_undo_keeps_a_copy_changed_since`.
- **Checked, no finding:**
  - history.rs: depth and memory budget, detached entries, retry on a partial undo;
  - edit undo: every undo / redo refuses unless the file is exactly what the last step left;
  - the trash paths: `trash_with_id` / `restore_trashed`, collision refusal;
  - the organize undo log: create-new, each move appended after it lands, synced at the end. A
    crash between a rename and its log line loses that one line, as its doc says;
  - the session and recent state files: tmp + rename, a damaged file is ignored.
- **Noted into T-049:** since F4, a single edit syncs its file on the UI thread, a few ms on
  SSD and more on an SD card. T-049 moves file work off the UI thread.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a hard link plus unlink is as good as a rename for blik's moves. **Would break
  if:** a filesystem refuses hard links with an error other than "not supported" and also
  refuses the fallback rename. Then the move fails loudly; nothing is lost.
- **Assumed:** syncing each edited file is cheap enough. **Would break if:** an edit on a slow
  card feels slower. One sync per edit is a few ms on SSD and more on SD cards; correctness wins.
- **Coverage, honestly stated:**
  - Read line by line: fileops.rs, edit_undo.rs, history.rs, the cull undo / copy / move paths,
    organize's apply and undo log, and the state files (session, recent).
  - main.rs (4,400 lines of UI state) and input.rs were covered by the passes (panics, blocking
    calls, flags), not read end to end.
  - Docs vs behaviour, and the D-ledger vs the code, were spot-checked (D-019, D-061, D-070,
    D-087 / D-094 feature sets); the rest is UNVERIFIED.

## How to verify
`just test` (the three new tests and every existing fileops / cull / edit-undo test).
