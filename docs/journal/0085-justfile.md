# 0085 - Makefile -> justfile (T-023)

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-104; D-052 (packaging per /pkgbuild + make-dist.md, whose item 7b says
  Rust projects drive packaging with a justfile)
- **Done when:** `just` lists the same targets, `just dist` passes its guards, docs say
  `just`, Makefile deleted.

> Plain English for an owner who does not read Rust fluently.

## What + why
blik's commands now go through `just` instead of `make`. Every old target kept its name, so
`make test` is now `just test`, `make dist` is `just dist`, and so on.
- **Bare `just` lists the recipes.** Like bare `make` before, it never builds or runs
  anything.
- **The packaging guide asks for it.** make-dist.md, which blik's packaging follows (D-052),
  says Rust projects use a justfile; the old Makefile was listed there as drift.
- **just is simpler here.** Its recipes are plain shell scripts without make's `$$` doubling
  and `\` line joins. `dist` and `clean` are now readable multi-line scripts.

What changed in use: the dirty-tree escape hatch is now `ALLOW_DIRTY=1 just dist`;
`just ALLOW_DIRTY=1 dist` also works.

## Concepts explained
- **justfile.** A list of named recipes, each a few shell lines, run with `just NAME`. Unlike
  make it tracks no files and rebuilds nothing by timestamps; it is only a command runner,
  which is all blik used make for.
- **`import 'standard.just'`.** The standard's shared recipes (`docs-check`, `hook`) live in a
  file copied from the standard's templates. blik's justfile pulls it in and sets
  `STANDARD_SKIP` itself. `allow-duplicate-variables` lets the later definition win.

## Key files walked
- `justfile` - every recipe; `_check-pkgver` (the leading `_` hides it from the list).
- `standard.just` - the standard's v2.6.0 template, unchanged; replaces `standard.mk`.
- CLAUDE.md, README, BENCHMARKS, spikes/README, DESIGN, dist/PKGBUILD and
  scripts/test-features.sh now say `just`. Older journals keep `make`: they record what was
  run then. D-104 says to read them as `just`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** `just` is installed wherever blik is developed. **Would break if:** a fresh
  machine lacks it - `pacman -S just` (Arch `extra`, no rustup involved). The package build
  itself never needs just: makepkg runs cargo directly.
- **Assumed:** the installed git hooks keep working. **Would break if:** they called make -
  they do not; they call `scripts/check-standard.sh` and `scripts/commit-msg.sh` directly, so
  nothing needs reinstalling.

## How to verify
- `just` lists the 14 old targets plus `docs-check` and `hook`.
- `just dist` into a scratch DIST wrote the same 368 files as `git ls-files`.
  - A pkgver drift (`PKGVER=9.9.9`) was refused.
  - A dirty TASKS.md was refused; `ALLOW_DIRTY=1` passed it.
- `just docs-check`, `just ascii-check` and `just fmt-check` are green.

## Owner test (H-28, 2026-10-07)
`h28.sh` ran `just --summary` from the repo root: 16 recipes, no Makefile left (CHECK ok).
Tagged v0.6.20.
