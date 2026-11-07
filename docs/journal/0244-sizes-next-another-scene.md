# 0244 - The sizes next goes to another scene (T-186)

- **Date:** 2026-11-07
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** none new (the bench's set; B-58, T-152)
- **Done when (TASKS T-186):** the sizes next goes to a picture of another scene (checked by the
  same difference), the earlier sizes next rows marked in BENCHMARKS, `just bench-test` passes.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
B-58 found why no viewer's next on public-sizes was ever seen on z20: the set's first picture,
`a-1mp.jpg`, is its second, `b-12mp.jpg`, scaled down. At fit size both fill the screen with the
same photo, so the screen probe waits for a change that is hardly there. Now the set's next goes
to `c-24mp.jpg`, another photo. Only the set's SET.toml changes, not its files: every box that
already holds the set (the fleet's pushed copies included) gets the fix with the repository and
needs no rebuild. The cost: the sizes next now decodes a 24 MP picture, not a 12 MP one, so a
sizes next before and after the change is never one series. BENCHMARKS marks the five rows that
ran the old next (B-30, B-36, B-42, B-48, B-58) and says which of their numbers stand: blik's own
timers do (blik decodes the second picture either way), a time read off the screen does not.

`make-sets.py` now checks it: for the two sets whose first and second are a measured next
(public-camera, public-sizes), it shrinks both to 64x48 grey and refuses a pair whose mean
difference is 10 of 255 or less, after a build and on its own with `--check-next`.

## Concepts explained (Python)
- **The difference measure.** Both pictures are shrunk to 64x48 by vips (turned by their EXIF
  first), each pixel made grey with the usual 0.299 / 0.587 / 0.114 weights, and the mean of the
  3072 absolute differences taken. It reads 3.1 for the old pair, 60.3 for the new one; B-58 read
  1.1 for the old pair by another resize, the same verdict.

## Key files walked
- `bench/make-sets.py` - `public_sizes` (its second), `check_next`, `scene_difference`, `--check-next`.
- `bench/images/public-sizes/SET.toml` - `second = "c-24mp.jpg"`.
- `BENCHMARKS.md` - the note "public-sizes' next before 2026-11-07" and the five rows.

## Measured
- `python -I bench/make-sets.py --set public-sizes,public-camera --check-next`: public-sizes
  a-1mp -> c-24mp 60.3 of 255, public-camera cc0-camera-01 -> cc0-camera-02 13.4 (both over 10).
- `just bench-test` passes.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a mean grey difference over 10 of 255 at 64x48 is a change every screen probe sees.
  **Would break if:** a probe samples a region where the two scenes agree; public-camera's 13.4 is
  near the line (one camera, similar scenes) and its next has been seen on every box so far.
- **Assumed:** matrix.toml's sizes runs (`--first b-12mp.jpg --second c-24mp.jpg`) are the ones the
  kit's long runs use, so their history is untouched.

## How to verify
- `python -I bench/make-sets.py --set public-sizes,public-camera --check-next`.
- The next sizes `--next` run on z20 sees the change (the kit's).
