# 0277 - alt+d keeps the sharpest of each near-duplicate group

- **Date:** 2026-11-10
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-271
- **Done when:** alt+d marks all but the sharpest of each group of the shown list, undoable;
  unit tests on generated groups with blurred copies (the sharp one stays unmarked, singles
  untouched, a tie to the first); the key starts the pass when the list is not measured; a
  status-plate line with the counts (T-101).

> Plain English for an owner who does not read Rust fluently.

## What + why
A burst or a few retakes leave several near copies of one shot, and the cull wants the
sharpest kept and the rest gone. blik already had both halves: `blik dupes` finds near copies
by a 64-bit picture hash (blik-dhash-v1, D-093), and shift+o's folder pass measures each
picture's sharpness (T-164). alt+d puts them together: the same pass now also hashes the
picture it already decoded, pictures 4 bits or fewer apart form a group (through each other,
as `blik dupes` joins them), and every picture of a group except the sharpest is marked. The
marks are ordinary marks: shift+m clears them, nothing moves until a cull key acts on them.

Pressed on a list the pass has not measured, alt+d starts the pass and the marks follow when it
ends ("alt+d: measuring 3 / 120, the marks follow"); unlike shift+o it does not sort the list.
A second alt+d on the same list marks at once, from the numbers already there.

## Concepts explained
- **One decode, two numbers.** The pass decodes each picture once (a JPEG at its smallest
  libjpeg-turbo scale that still covers 512 px); the sharpness plugin and the hash both read that
  copy. The hash uses blik-dhash-v1's arithmetic, but on the small copy, so a file's value can
  differ by a few bits from the one `blik dupes` prints for the full decode; it never leaves the
  session, so the contract with the media library organizer is not touched.
- **Union-find.** Grouping "near" pictures is done with a union-find: each picture starts as its
  own group, and every pair close enough joins their groups. `blik dupes` had this inside its
  `find`; it is now `dupes::near_groups`, which both use, so the CLI and the key group alike.
- **Pure function, thin key.** `sharpness::keep_sharpest` takes plain lists (numbers, hashes) and
  returns positions to mark, so its tests need no picture; the key in `main.rs` only gathers the
  lists and sets the marks.

## Key files walked
- `crates/blik-core/src/dupes.rs` - `near_groups`, lifted out of `find` unchanged.
- `crates/blik-core/src/sharpness.rs` - `Measured` (sharpness + hash per path), the pass's
  `measure` returning both, `keep_sharpest` and its `Kept`, `Refusal::line_for`.
- `crates/blik/src/main.rs` - `start_sharp_pass` (shared by shift+o and alt+d),
  `mark_dupes_keep_sharpest`, `keep_sharpest_now`, the pending marks in `poll_pass`.
- `crates/blik-core/src/input.rs`, `chrome.rs`, `default-config.toml` - the command
  `mark_dupes_keep_sharpest` on alt+d in the viewer and the grid, and in the menu.
- `scripts/plugin-test.py` - case D on generated near copies (`wave_scenes`).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 4 bits on the 512 px copy separate retakes of one shot from different shots, as
  they do for `blik dupes` on full decodes. **Would break if:** two different photos of a plain
  scene (sky, a wall) hash within 4 bits: one of them is marked. The marks are only marks; the
  owner sees them before a cull. **DESIGN bet:** D-271.
- **Assumed:** chaining (A near B, B near C) is what the owner wants for a burst that drifts.
  **Would break if:** a long pan chains unlike ends into one group and keeps only one picture
  of it. **DESIGN bet:** D-271.
- **Assumed:** the sharpest by variance of the Laplacian is the keeper. **Would break if:** a
  noisier copy reads sharper (noise raises the variance); Luminary's O-4 tunes no threshold yet.
  **DESIGN bet:** D-252, D-271.
- **Assumed:** the grouping's pairwise loop on the window thread is cheap: n^2 / 2 XOR and
  popcount, about 2 million for 2000 pictures, a few milliseconds. **Would break if:** a list of
  tens of thousands: then it belongs on a worker.

## How to verify
```
python -I ../bench_kit/tools/busy.py -- cargo test -p blik-core --features wasm -- keep_sharpest the_pass dupes
python -I ../bench_kit/tools/busy.py -- python -I scripts/plugin-test.py   # 107/107, case D
```
Results: unit tests PASS; plugin-test 107/107 on the dev build, case D: "3 marked in 2 groups
at positions 0 2 4" (the two soft copies of scene A, the soft copy of B; the sharp ones and the
single scene unmarked), the list's order kept, shift+m clears, a second alt+d marks at once
with one pass. `just test` 562, `just test-minimal` 462, clippy both ways clean.
