# 0257 - The release's video suite only on video changes (D-249)

- **Date:** 2026-11-07
- **Commits:** (this commit); the ruling in `4ccac44`
- **Tier:** 2
- **Decisions:** D-249 (amends D-231)
- **Done when (the plan approved 2026-11-07):** `just installed-test` takes
  `VIDEO=auto|1|0`; auto runs the video part when a video file changed since the last tag
  before this version; a skip is printed and recorded in the version's mark; `VIDEO=0` runs
  chrome + dialog only.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner, 2026-11-07: "Let's finish them, then we focus on image side again, skipping the
lenghty video tests for each release, ok?". Every release ran the video suite on its
packaged binary (D-231), about 300 s, also for releases that touched only pictures. Now the
script looks at what the release changed: the video files since the last tag before this
version (the player, the tiles, `--tile-into`, the video tools, the suite itself). If none
changed, it runs the chrome and dialog suites (about 40 s) and says so: `NOTE: video part
skipped: no video code since vX`. A video change inside main.rs, or a bump of eframe, glow
or libmpv, is the session's call: `VIDEO=1` (D-199's list).

## Concepts explained
- **`git describe --tags --abbrev=0 --exclude=vX`:** the newest tag reachable from HEAD that
  is not this version's own, so a rerun after tagging still compares with the release
  before.
- **The mark:** `bench/scratch/installed-test-<version>.ok` keeps a version from running
  twice; it now says which suites ran, and a mark with the video skipped does not stop a
  `VIDEO=1` run.

## Key files walked
- `scripts/installed-test.sh` - the `VIDEO` choice, the path check, the suite list, the
  mark.
- `justfile` - the `installed-test` recipe's comment.

## Measured
- `VIDEO=0 sh scripts/installed-test.sh target/release/blik`: the NOTE line, chrome 33/33
  (15 s), dialog 31/31 (25 s), the mark "(chrome, dialog; video skipped: VIDEO=0)".
  `VIDEO=bad` refuses (exit 2). For 0.6.71, auto compares with v0.6.70 and finds video.rs
  and video-test.py changed: the video part runs.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the five paths hold all video code that can break alone. **Would break if:**
  a change in main.rs's video parts or in a dependency breaks videos and the session does
  not set `VIDEO=1`; `just video-test` per video commit (D-199) still catches most of it
  before a release. **DESIGN bet:** D-249, D-199.

## How to verify
- `VIDEO=0 just installed-test target/release/blik` (the NOTE, two suites).
- `just installed-test` on a release that changed video.rs (the line `video part: runs
  (...)`).
