# 0364 - `just test` reads its RAW files from a local copy, never the NAS (T-325)

- **Date:** 2026-11-15
- **Commits:** (this commit)
- **Tier:** 2 (T-325's done-when, ruled with D-327)
- **Decisions:** D-327 (the local copy bench/local/public-raw, `just test-sets`); D-298 (the bench's sets on the
  NAS, still true for every other set)
- **Done when:** `just test` takes the same time with the NAS mounted, slow or away, and the RAW test still
  checks the nine files (from the local copy; under `just test` a missing copy fails, never skips)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
One unit test, `raw::tests::the_public_raw_set_opens_by_its_previews`, opens the nine CC0 camera RAW files and
checks each preview's size. Since T-246 the files sat on the NAS behind the bench/images symlink, and on
2026-11-15 the share was slow: the test read 139 MB for 927.77 s and held `just test` for 16 minutes (journal
0363). With the share unmounted it skipped instead, so a slow NAS cost time and an absent one cost the check.

The test now reads `bench/local/public-raw`, a copy on this disk that `just clean` leaves alone. The new
`just test-sets` (scripts/test-sets.py) fills it from bench/images/public-raw when the NAS has the files, or
else from raw.pixls.us through `bench/fetch.py --dest`. Each file is checked against the SHA-256 that
bench/sets/SOURCES-raw.toml pins, so the copy is the cameras' own files byte for byte. Only this set moved:
the suites still stage their sets from the NAS (D-298), and the brisque test that reads public-camera is
`#[ignore]`, so it is not part of `just test` (T-325's row said otherwise; corrected).

`just test` and `just test-minimal` set `BLIK_TEST_SETS=1`. With it, a missing copy fails the test with
"run `just test-sets`". Without it (makepkg's check() in the package build, a bare `cargo test`) the test
skips and says so, since the tarball carries no images.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **`env!` against `std::env::var_os`:** `env!("CARGO_MANIFEST_DIR")` is read once, when the test is
  compiled, and gives the crate's folder. `std::env::var_os("BLIK_TEST_SETS")` is read when the test runs,
  so the same test binary fails under `just test` and skips under makepkg.
- **A `.part` file, then a rename:** the copy goes to a hidden `.NAME.PID.part`, is hashed, and only a match
  is renamed into place. A rename within one folder is atomic, so a copy cut short never looks finished.

## Key files walked
- `crates/blik-core/src/raw.rs` - the test's folder and its fail-or-skip branch.
- `scripts/test-sets.py` - keep, copy from the NAS, else download; the SHA-256 check.
- `bench/fetch.py` - `--dest DIR`.
- `justfile` - `test-sets`, and `BLIK_TEST_SETS=1` in `test` and `test-minimal`; `.gitignore` - `/bench/local/`.

## Measured
- The fill: 9 files copied from the NAS in 1 s (the share was fast again by then); a second run kept all 9.
- `fetch.py --dest` downloaded one file (the CR3, 6.74 MB) from raw.pixls.us, byte-equal to the NAS copy.
- The RAW test from the local copy: 0.58 s, against 927.77 s from the slow NAS.
- The copy moved away: with `BLIK_TEST_SETS=1` the test fails with "bench/local/public-raw is missing: run
  `just test-sets` (D-327)"; without it, it skips.
- `just test` with the NAS mounted: 20 s, 685 tests passed (16 min on journal 0363's commit). With the NAS
  away: not timed, since unmounting the share is the owner's. No test in `just test` reads bench/images now:
  `grep -rn bench/images crates/` finds only the `#[ignore]` brisque dump.
- `just test-minimal`, both clippy runs (0 warnings) and `just fmt-check` passed.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the local copy stays what SOURCES-raw.toml pins. **Would break if:** someone edits a file in
  bench/local by hand. `just test-sets` then finds the mismatch and makes the file again; `just test` alone
  does not hash the files. **DESIGN bet:** D-327.
- **Assumed:** no other unit test reads bench/images. **Would break if:** a new test does: grep
  `bench/images` in crates/ before adding one.

## How to verify
- `just test-sets` - prints `9 files checked ... 9 kept`.
- `cargo test -p blik-core the_public_raw_set` with and without `BLIK_TEST_SETS=1`, the copy moved away.
