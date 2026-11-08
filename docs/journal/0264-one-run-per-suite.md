# 0264 - One run per suite in a release (D-258)

- **Date:** 2026-11-08
- **Commits:** (this commit)
- **Tier:** 2
- **Decisions:** D-258 (the owner's ruling), D-249 (the video part by its files, now one area of
  several), D-228 (the agent builds and tests the package)
- **Done when:** the release flow names no `just test-package`; `just installed-test` picks
  the suites whose files changed since the last tag and prints the pick with `DRY=1`; 0.6.73's
  pick is chrome, dialog, plugin, ipc

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner, 2026-11-08, during 0.6.73's release: "every release, 20 minutes of tests,
this is getting crazy". Measured from that release's log times: 14 minutes of test and build
runs. 7 went on the code commit's checks, 6.5 on the release chain. Much of it repeated
itself:
- the same 546 unit tests ran three times (`just test`, the pty half of `just test-package`,
  makepkg's check());
- plugin-test ran four times (twice while the feature was built, once on the dev build, once
  on the package);
- blik was compiled in release mode three times.

The owner ruled "one run per suite":
- `just test-package` leaves the release flow. makepkg's check() runs the same tests in the
  tree the package is built from, so it is the gate; if it fails, the cost is one rebuild.
- The headless suites run once, on the packaged binary, inside `just installed-test`. That
  script now decides which suites a release needs. chrome and dialog always run (under a
  minute together). video, plugin, ipc, compare and collage run when one of their files
  changed since the last tag, the way the video part already worked (D-249).

## Concepts explained
- **An area is a list of files.** Each suite has the source files it tests. For the plugin
  suite these are the plugins, `plugin.rs`, `sharpness.rs`, `lut.rs`, `xmp.rs` and the test
  script itself. `git diff --name-only <last tag>..HEAD -- <those files>` prints a name when
  any of them changed; then the suite runs. `DRY=1` stops after printing the pick, so the
  choice can be checked without a rig. `SUITES="..."` forces a list, as `VIDEO=1` forces the
  video part.
- **A suite run during a build is not a release check.** While a feature is built, its own new
  cases are run until they pass; that is part of writing them. What the ruling removes is
  running every suite again on the dev build before the release runs them on the package.

## Key files walked
- `scripts/installed-test.sh`: `area()` and the pick; the marker remembers which suites passed.
- `CLAUDE.md` (Release, Tests, Commands), `justfile` (`test-package`'s comment).

## Measured
- `DRY=1 sh scripts/installed-test.sh` on 0.6.73: chrome dialog plugin ipc (sharpness.rs and
  input.rs changed since v0.6.72); `VIDEO=1` adds video; `SUITES=chrome` gives chrome alone.
- `SUITES=ipc` on the 0.6.73 package: 266/266 in 37 s.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** check() catches what `just test-package` caught. **Would break if:** a bug
  shows only with optimisations (test-package's release half); check() builds its tests
  without them, so the bug reaches installed-test or the owner. **DESIGN bet:** D-258.
- **Assumed:** each area's file list covers what its suite tests. **Would break if:** a
  change in main.rs breaks a suite whose area does not list main.rs (most features touch
  main.rs, so listing it would run every suite every time); then the session forces the suite
  with `SUITES=` when its change touches that suite's keys or views.

## How to verify
- `DRY=1 sh scripts/installed-test.sh /usr/bin/blik` prints the pick.
