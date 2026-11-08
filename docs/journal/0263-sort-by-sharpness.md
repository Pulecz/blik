# 0263 - Sort by sharpness and mark below the shown picture (T-164)

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-253 (the owner's rulings: the split, mark-below, the keys, memory only),
  D-257 (the built shape: when the pass starts, its width, the re-sort, what has no number),
  D-252 (the 512 px area copy), D-107 (file work off the window thread)
- **Done when:** (agreed 2026-11-08, "Agree as drafted") the status plate shows the order and
  "measuring N / M" while the pass runs; pictures not yet measured sort last, in name order,
  and alt+m refuses with a line until the pass is done; the cursor stays on its picture when
  the order changes; shift+m clears the marks alt+m set; the window's frames keep their pace
  during the pass (frame stamps); the time per picture on the CC0 camera set measured and
  filed as a B-n; unit tests for the order and the mark rule on generated results; a headless
  check on generated sharp and blurred pictures (shift+o orders them, alt+m marks exactly the
  blurrier ones); `just test`

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Culling a shoot often starts with "which of these are blurred?". The `i` overlay already
showed one picture's sharpness (journal 0259); now shift+o measures the whole list and puts it
in order, sharpest first. You step down to the last picture still worth keeping and press
alt+m: every picture less sharp than that one is marked, ready for Delete or a move key. Your
eye sets the line, so blik needs no "blurry" threshold, which Luminary has not calibrated yet
(its O-4; D-253). shift+o again puts the list back in its own order; the marks stay. shift+m
clears them, as it always did.

The measuring happens on worker threads, never on the window's (D-107): the window keeps
drawing and taking keys while the status plate counts "sharpest first: measuring 12 / 240
...". The order fills in as numbers land (re-sorted every half second, D-257), and alt+m
refuses until every picture is measured, so a mark never misses a picture measured later. The
numbers stay in memory for the session (D-253: no disk cache): leaving the folder and coming
back measures again, but only the files whose size or modification time changed.

## Concepts explained
- **A stable sort keeps the list's own order among equals.** `sharpness::order` sorts
  positions by their number, highest first, and puts the positions without a number after
  all the others. Rust's `sort_by` is stable: two pictures that compare equal stay in the
  order they had. So the pictures not measured yet (or with no number at all: a video, a
  comic book, a picture that did not decode) keep the folder's own order at the end, which is
  what the done-when asks.
- **The order is a list of ids, not of positions.** Every picture in blik's list has an id
  that never changes (the cull work of v0.2 relies on it). `Playlist::reorder` takes the new
  order as ids and moves the items; the marks are kept by id, so they follow their pictures,
  and the cursor is found again by its id, so the picture you are looking at stays on screen.
  The prefetch and the grid's thumbnails are keyed by id too, so a reorder throws nothing
  away; the prefetch only re-centres on the cursor's new neighbours.
- **The workers share one queue.** The pass starts `[perf] thumb_workers` threads (default
  6, the same width as the grid's thumbnail pool, because it is the same kind of work: read a
  file, decode it small). They share a counter: each takes the next file number and measures
  that file. Each worker has its own plugin runtime, because a WASM instance belongs to one
  thread. A result goes back over a channel, and the worker wakes the window, which takes the
  results at its next frame. Dropping the pass (a folder change) sets a stop flag that each
  worker checks before its next file.
- **Why a JPEG decodes at 1/8.** libjpeg-turbo can decode a JPEG at 1/8, 1/4 or 1/2 of its
  size. A 4864 x 3648 photo at 1/8 is 608 x 456, still more than the 512 px the measure
  needs. It saved less than expected, about 30 % (B-66): the compressed data has to be read
  in full at any scale, and on a 10 MB file that is most of the work.

## Key files walked
- `crates/blik-core/src/sharpness.rs` (NEW): `order`, `below` and its refusals, `Results`
  (path, size, mtime, number), `Pass` and its workers, `measure`.
- `crates/blik-core/src/playlist.rs`: `reorder`.
- `crates/blik-core/src/jpeg_thumb.rs`: `scaled_upright`, the scaled decode without the
  thumbnail's downscale.
- `crates/blik-core/src/input.rs`, `chrome.rs`, `default-config.toml`: `sort_next` on
  shift+o and `mark_below` on alt+m in the viewer and the grid, their menu entries.
- `crates/blik/src/main.rs`: `sort_next`, `apply_sharp_order`, `poll_pass`, `mark_below`;
  `forget_list` drops the pass; an alert also prints `blik: alert ...` under `--verbose`.
- `scripts/plugin-test.py`: cases X, Y, Z.

## Measured
- `just plugin-test` 99/99. X, Y, Z on six generated checkerboards blurred by 0 to 5 pixels
  and named against their blur:
  - alt+m before any pass refused with "alt+m: shift+o measures the sharpness first";
  - shift+o measured all six, and the cursor stayed on a.png;
  - read over the socket, the order was b d f a e c, the blur's order;
  - alt+m on the third marked exactly positions 3 4 5, and shift+m cleared them;
  - shift+o again went back to a b c d e f;
  - the window thread's work was at most 0.8 ms a frame during the pass, with frames at most
    13.4 ms apart;
  - with `[plugins] assess = false`, shift+o said why and nothing was measured.
- B-66 (`bench/images/public-camera`, ten CC0 photos of 4864 x 3648):
  - **Time:** one worker took 705 ms for the ten (70 ms a photo); six workers took 162 ms
    warm and 165 ms cold (about 16 ms of wall time a photo).
  - **The window:** at most 1.1 ms of the window thread's work per frame.
  - **The number:** the pass's number was within 0.989 to 1.034 of the full decode's 512 px
    copy, and the ten came out in the same order both ways.
- `just test` 546, `just test-minimal` 457, `just ipc-test` 266/266, and clippy clean both
  ways.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the sharpness on a 1/8 decode orders a folder as the full picture would.
  **Would break if:** a set of soft, low-detail pictures whose differences live in the
  finest pixels; then the 1/8 copy hides them. Measured on ten CC0 photos only (same order,
  within 3.4 %). **DESIGN bet:** D-257.
- **Assumed:** six decodes at once are fine wherever the thumbnail pool runs six. **Would
  break if:** a small machine with `[perf] thumb_workers` left high swaps during the pass on
  big non-JPEG files (each worker holds one full decode); then the pass needs its own,
  smaller width.
- **Assumed:** re-sorting every 500 ms while the pass runs is calm enough. **Would break
  if:** the owner riffles during a long pass on a slow mount (sshfs, journal 0094) and the
  pictures around the cursor keep changing; then the order applies only at the end.
- **Assumed:** a list's own order, as it was at the first shift+o, is what "back" means.
  A file renamed meanwhile keeps its old place. **Would break if:** the owner expects back to
  re-run the folder's `[view] sort`; that would be a reload.
- **Assumed:** about 16 ms a photo extrapolates to about 16 s for 1000 photos. UNVERIFIED on a
  real folder; the owner's NAS folders are read-bound (journal 0094) and will be slower.

## The owner's test (H-111, 2026-11-08)
blik 0.6.73 installed (the package's sha256 matched /usr/bin/blik), h111.sh run on the ten CC0
camera photos; v0.6.73 tagged on it.
- **By eye:** "plate and dots: yes": shift+o's "10 of 10 measured" and alt+m's dots on the
  last five cells in the grid.
- **The counts:** the pass 1, the clear 3, the five marks 0, so the script printed CHECK FAIL.
  Its grep wanted `mark_below 5 marked at positions 5 6 7 8 9` exactly, which holds only after
  exactly four Right presses from Home; the owner saw the dots, so the press count differed.
  The script deleted blik's output with its folder, so which positions were marked is lost.
  Not a blik fault; POSTMORTEM 2026-11-08 (h111), and h112 checks the action, not the route.
- **The note:** "blik feels much slower with this many plugins". Measured the same hour
  (image_viewer_organizator:B-68): with the `i` overlay on, its five WASM plugins take 52-105 ms
  of the window thread for each new picture (tilt 33-85, assess 11-16, colours 5, screenshot
  1-3, histogram 1-3); with `i` off, or `wasm = false`, nothing runs. Each was accepted alone
  (tilt's 90 ms in DESIGN 14.1, assess's 12-31 in journal 0259); together they hold every
  step of a riffle about a tenth of a second. T-210 moves them off the window thread (its
  done-when is the owner's). Whether the owner had `i` on is asked (UNVERIFIED): with it off,
  0.6.73 runs no plugin per picture, and the slowness would be elsewhere.

## How to verify
- `cargo test -p blik-core --features wasm --lib -- sharpness reorder` (5 tests).
- `just plugin-test` (cases X, Y, Z).
- By eye: `blik bench/images/public-camera`, then shift+o (the status plate counts, then reads
  "sharpest first: 10 of 10 measured"); step to a middle picture, then alt+m (the marked dots
  appear on the less sharp ones in the grid, Enter).
