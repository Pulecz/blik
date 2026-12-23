# 0539 - The files a public repository needs (T-069, D-444)

- **Date:** 2026-12-23
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-444

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
blik goes public one day (D-127). A checking program of the standard says what is missing or must not go out. This commit
does everything on its list that lies in the current files and needs nobody's yes.

The README now says in its first lines who wrote blik: five models, no human line by line. Its comparison with swayimg, qView
and Geeqie has blik's bad numbers too: more memory, slower from a network disk.

## Choices worth knowing
- **This PC's name stays in the files.** It stands there 1179 times and in the history 30,000 times. The rewrite of the history
  replaces a name everywhere at once, file names included, so tables, raw files and the scripts that read them stay in step.
  By hand they would not.
- **Home folders in tests** were `/home/user`, `/home/user`, `/home/user`. The checker cannot know that nobody is called u, so they
  are `/home/user` now, the one name it takes for an example.
- **One recipe for two packages.** The package for the AUR differs from blik's own in five places. A script writes it, and
  stops when one of the five lines is not where it expects it.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** what the README says of the other three still holds. It was read from their sources in 2026-08 to 2026-10 and
  measured on the date in the row. **Would break if:** nobody looks again before the release.
- The fonts' licences are copies from the crate that holds the fonts; a new version of it can bring other fonts.

## How to verify
`python -I scripts/aur-pkgbuild.py https://github.com/example/blik | bash -n`; `release-check --only
credit,comparison,presence`. 