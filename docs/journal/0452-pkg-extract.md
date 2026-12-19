# 0452 - The release's unpacked packages pruned to the last two (T-466)

- **Date:** 2026-12-19
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-188, D-297 (the suites and the replays run on the packaged binary); rule 35 (a run's disk)
- **Done when:** one just recipe extracts the newest package into bench/scratch and removes every pkg-* dir
  but the newest two, a test on a scratch tree shows both, and working-rules' Release names the recipe.
- **Disk:** bench/scratch 8.2 GB -> 7.6 GB, `du -sh`; 13 dirs removed (pkg-0.6.121 .. pkg-0.6.136b)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
Each release runs its headless suites and the owner test's replay on the binary inside the built package, not on
the dev build (D-188, D-297). The session unpacked the package by a hand `bsdtar` line into
bench/scratch/pkg-VERSION, and nothing ever removed the older ones: fifteen dirs by 0.6.138, one with a hand-made
name (pkg-0.6.136b). `just pkg-extract` now does both halves. It unpacks this version's package fresh, replacing
an earlier build's dir of the same version rather than merging into it. Then it removes every older `pkg-<x.y.z>`
dir but the newest two: the one under test, and the one before it for a FAIL that needs comparing (as the h182
replay did on 0.6.137 this session).

## Concepts explained
- **Remove only what the program owns** (python_lesson_learned, processes.md): the script deletes only
  directories named `pkg-<x.y.z>` plus optional letters, directly in bench/scratch. A symlink of that name,
  any other name (`replay/`, a file) and the folder itself stay.
- **Fresh, then swap:** the package unpacks into a hidden `.pkg-VERSION.part-PID` dir, which is renamed into
  place once complete. A failed unpack leaves the old dir as it was.
- **Version order, not text order:** `0.6.9 < 0.6.10`, and a letter sorts after its number (`0.6.136b` after
  `0.6.136`).

## Key files walked
- `scripts/pkg-extract.py` - `package_of`, `extract`, `prune`, `selftest`.
- `justfile` - `pkg-extract` runs the selftest, then the real extract of Cargo.toml's version.
- `docs/working-rules.md` - Release and Commands name it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** nothing outside a release reads a pkg dir older than the newest two. **Would break if:** a
  comparison needed an older package. It is unpacked again from dist/ by hand; the packages there stay.
- **Assumed:** dist's file name is `blik-X.Y.Z-R-x86_64.pkg.tar.zst`. **Would break if:** the package changes
  architecture or name: the script then fails loudly with "no dist/blik-X.Y.Z-*-x86_64.pkg.tar.zst".

## How to verify
- `python -I scripts/pkg-extract.py --selftest`: a scratch tree with packages 0.6.10-1 and 0.6.10-2 and dirs
  pkg-0.6.8, 0.6.9, 0.6.9b, 0.6.10 (with a stale file), a symlink pkg-0.6.1, a file and `replay/`. Afterwards
  pkg-0.6.10 holds pkgrel 2 and no stale file, 0.6.9b and 0.6.10 are kept, 0.6.8 and 0.6.9 are gone, the rest
  is untouched, and a version without a package fails.
- `just pkg-extract` on 0.6.138: removed 13 dirs, kept pkg-0.6.137 and pkg-0.6.138.
