# 0337 - The collage holds back the hidden picture's upload (T-286, D-317)

- **Date:** 2026-11-14
- **Commits:** (this) the fix and blackheal's new checks
- **Tier:** 2
- **Decisions:** D-317 (new), D-316 (amended: the heal stays as the net)
- **Done when:** the owner's option 1 (2026-11-14): blackheal with its 0-switched condition FAILs on
  0.6.98 and PASSes on the fix; leaving the collage, and a cell full size, still show the picture;
  the owner's play shows no black (H-142)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Journal 0336 placed T-285's trigger. While the collage is open, blik still keeps the list's current
picture ready behind it. At a page turn, that picture's texture went to the GPU in the same frames
as the new video cores started, and the first of them decoded black on VA-API. You ruled option 1
(D-317):
- while the collage's page covers the window, that picture is not uploaded at all;
- it goes up when the collage closes, or when a cell goes full size and the main view shows it;
- the heal (D-316) stays: a core that reads black twice still switches to software decoding.

The change is one condition in the upload: `upload && !self.collage_on()`. `collage_on` already
existed: the collage is open and no cell is full size. The upload's other checks run again every
frame, so the first frame after the collage closes uploads the picture as before.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Shadowing a `let`:** `let upload = upload && ...;` makes a new `upload` from the old one. The
  original reasons to upload stay in one place, and the collage's veto is one line beside them.
- **Why the heal stays:** the trigger is known; the mechanism is not (T-287). Another upload, say a
  tile's or the viewer's, could still black a core, and the net catches it at the cost of a 1-2 s
  flash and some CPU.

## Key files walked
- `crates/blik/src/main.rs` - the `upload` decision before `texture_of(&ctx, "current", ...)`.
- `crates/blik/src/collage.rs` - `collage_on`: open and not `zoomed`.
- `scripts/video-test.py` - `blackheal_part`:
  - its two page-turn checks also need 0 cores switched to software;
  - Right + Enter shows a2.jpg full size, lit;
  - Enter back to the page, Left, Esc closes the collage onto a1.jpg, lit (Esc on a full-size
    cell closes the whole collage, D-262).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nothing needs the current picture's texture while the collage's page is on screen.
  **Would break if:** a view reads `self.tex` under the collage (an overlay, a plugin line on the
  current picture). The wasm plugins' lines for that picture now come when it uploads. **DESIGN
  bet:** D-317.
- **Assumed:** the skip removes the black on the owner's route. **Would break if:** the owner's
  black after `-` (h141 run 1, v8 current) has another trigger. Then the heal still switches that
  core, and h142's count shows it. **DESIGN bet:** D-316, D-317.

## The release and the owner's test (0.6.99, 2026-11-14)
- installed-test on the package's binary: video 284 / 284, chrome 33 / 33, collage 58 / 58 and
  1 / 1, dialog 31 / 31 (134 s of 220 s). The pick first skipped blackheal, collagevideo and
  collageload, though the fix is in main.rs: their areas now name main.rs (1c57aa3); the
  collage suite was forced with `SUITES`, its own pick is T-288.
- H-142 run 1: no cell went black or blocky; 14 cells started, 14 first frames, 53 lit samples
  with 0 black, 0 cores switched to software. The play overlapped the suite's start, so the GPU
  carried the headless rig's videos too.
- `/usr/bin/blik` is the package's binary (sha256 aefecf23...); tagged v0.6.99 (41c6718).

## How to verify
- `PARTS=blackheal just video-test`: on 0.6.98 (`BLIK=/usr/bin/blik`) the Backspace check FAILs
  with 1 core switched; on the fix every check PASSes with 0 switched.
- The owner's H-142: the page-turn route, no black flash, 0 cores switched.
