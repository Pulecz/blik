# 0078 - Bulk rotate / flip over the marked images, one prompt, one undo (T-046)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-091 (owner ruling 2026-10-07 on RESEARCH_bulk-rotate.md PROPOSED); D-038
  (no trim), D-061 (one history), D-048 / D-053 (edit undo stores)
- **Done when:** owner ruling, then tests on generated aligned + unaligned JPEGs and a GUI
  proof (owner, H-24).

> Plain English for an owner who does not read Rust fluently.

## What + why
alt+r, alt+shift+r, alt+h and alt+v now act on the marked images, else the shown one, like
the cull keys do. With more than one image:
- blik reads each file's header first: the size and the block grid, no decoding. Each file is
  then one of: turns losslessly, needs a re-encode (a JPEG whose edges do not fit its 8 or
  16 pixel blocks), PNG (re-encoded, which is lossless), or not written back (other formats).
- **All lossless:** it just runs.
- **Some would re-encode:** one prompt shows the counts. Enter = all, s = the lossless ones
  only, Esc = nothing. With `[edit] jpeg_lossy_fallback = false` there is no Enter.
- The writes run in the background with a `writing 3/12 ...` line. The end says
  `rotated CW 12: 9 lossless, 3 re-encoded, 0 skipped`.
- `u` turns the whole set back in one step; shift+u does it again.

This is the gap RESEARCH_bulk-rotate.md found: other tools trim or re-encode without saying
so, or ask once per photo. One summary before acting is what none of them does.

The view rotation (`r`) is not baked into a marked set, the same as for exports: it belongs
to the one image on screen.

## Concepts explained
- **Perfect transform rule.** libjpeg-turbo can turn a JPEG losslessly only when the edges it
  moves to the top or left are whole blocks. Which edges matter depends on the turn: a
  left-right flip needs the width to fit, a 90-degree turn the height, a 180 both.
  `perfect_possible` encodes the rule. A test checks it against the real libjpeg-turbo for
  all 8 turns, 4 sizes and 3 block layouts, so the prompt never promises "lossless" for a
  file that would then re-encode.
- **One undo step for many files.** The history holds a list of the per-file undo records
  as one entry. The memory budget (`undo_memory_mb`) counts all of them together.

## Key files walked
- `crates/blik-core/src/edit.rs`:
  - `bulk_class` + `jpeg::perfect_possible` (the header rule);
  - `write_bulk` (the run: skips, counts, records); `BulkResult::line`.
- `crates/blik-core/src/edit_undo.rs` - `undo_all` (newest first; failures that can still be
  retried are kept).
- `crates/blik-core/src/history.rs` - `Action::Edits` / `Redo::Edits`, counted in the memory
  budget.
- `crates/blik/src/main.rs`:
  - `start_bulk` (classify, prompt or run), `run_bulk` (the worker), `poll_bulk`;
  - `show_bulk_prompt`; the undo / redo arms;
  - undo / redo and new writes wait while a bulk run is going.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the header rule equals libjpeg-turbo's (tested for every op). **Would break
  if:** a file says one thing in its header and the transform refuses for another reason (a
  damaged file). That file is then counted as skipped, never silently re-encoded.
- **Assumed:** a cull op during a bulk run is rare. **Would break if:** a file is moved
  mid-run. Its write fails and is counted as failed with the reason; nothing is lost.
- **Assumed:** a bulk step need not survive a restart. Single edits persist their undo record
  (D-053); a bulk step lasts the session, and the originals of re-encoded files are in the
  trash (with `undo = "trash"`) either way. **DESIGN bet:** D-091.

## How to verify
- `make test`:
  - `edit::tests::jpeg_tests::bulk_rule_matches_libjpeg_turbo_for_every_op_and_edge`;
  - `bulk_write_counts_skips_and_undo_all_restores`;
  - `history::tests::a_bulk_step_counts_all_its_memory_records`.
- Owner (H-24): mark copies, including an unaligned JPEG; alt+r -> the prompt with counts;
  Enter; `u`; shift+u.

## Owner test (H-24, 2026-10-07)
Three marked files (the camera JPEG, `aligned.jpg`, `odd.jpg`):
- `s` gave "rotated CW 2: 2 lossless, 0 re-encoded, 1 skipped";
- `u` turned them back;
- alt+r then Enter gave "rotated CW 3: 2 lossless, 1 re-encoded, 0 skipped".

The screenshots show the three turned and the two unmarked files upright. Tagged v0.6.16.
