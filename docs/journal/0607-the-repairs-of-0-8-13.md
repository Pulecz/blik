# 0607 - The repairs of 0.8.13, and fuzzing again

- **Date:** 2027-01-01
- **Commits:** (this) and the ones after it up to the release
- **Tier:** 2
- **Tasks:** T-646, T-648, T-649, T-650, T-653
- **Decisions:** D-542 (fuzzing comes back with releases)
- **Done when:** each repair has a test that failed before it, and the 28 fuzz targets ran their time on this code

> Plain English. Somebody read the public repo and said, rightly, that the fuzzing it speaks of is old. So it runs again on the
> code of today, and from now on before each release that changes how blik reads files. Beside it the small repairs that waited
> for this version.

## Fuzzing again (T-653)
**What:** a fuzz target feeds one reader of blik with broken files, millions of them, and keeps those that reach new code. Kept
ones are the corpus: the next run starts from them. `scripts/fleet-fuzz.sh` sends the crates, the corpus and cargo-fuzz to a
box of the fleet, runs all 28 targets there, brings back what the corpus gained and deletes the rest there.

**Why the SVG target has an hour:** in November it did not find a crash that was planted for it within 15 minutes, so a quiet
run of 15 minutes says little there. `fuzz-run.py --long image_svg=3600` starts it first, beside the others, and the whole run
is no longer for it.

**Why not on GitHub:** its logs are public. A crash is a fault somebody could use, and would stand there before its repair.

## Key files walked
- `scripts/fleet-fuzz.sh` - the run on a box; `scripts/fuzz-run.py` - `longer`, and `slots` in `main`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the libraries of the box (libheif, libjxl and the others) are the ones blik meets on Arch, for the box is an
  Arch of the same week. **DESIGN bet:** D-542.

## How to verify
`just fuzz-fleet testpc` ends with `CHECK ok: no crash, no stuck run`.
