# 0048 - v0.6.4 tagged; namcap only when packaging changes; a deep audit gates v1.0

- **Date:** 2026-10-07
- **Commits:** this commit; tag `v0.6.4` -> 1cdb542
- **Tier:** 2 (decide-session, docs only)
- **Decisions:** D-062, D-063
- **Done when:** tag on the tested commit; the two rulings are ledger rows; T-030 exists
  with its place in the v1.0 order.

> No code changed.

## What + why
The owner confirmed the 0.6.4 package (`u` walks back, shift+u redoes), so v0.6.4 is tagged.

**namcap (D-062).** The owner asked why every 0.6.x package test carried a namcap step: the
output was the same four expected warnings each time, and namcap only reads the package, so
the agent can run it. Both points stand. namcap's answer depends on the PKGBUILD, the Cargo
features and the libraries the binary links - none of which changed between 0.6.1 and 0.6.4.
From now on the agent runs `namcap dist/PKGBUILD` on every version bump (seconds), and
namcap on the built package itself only when one of those inputs changed, or at a minor
milestone such as v0.7.0 - never as a line in the owner's test item.

**A deep audit before v1.0 (D-063, T-030).** The owner noticed that every slice this cycle
turned up a bug in something else: the HEIF regression (T-001), the cull undo freeze, the
trash slowdown 0.6.3 introduced, the selftest's relative path, README drift. Building finds
them by accident; an audit looks on purpose. T-030 is a read-through with evidence of every
file operation, panic path, error message, blocking call on the drawing thread, and the docs
against the behaviour. It runs BEFORE the full benchmark: fixes from an audit can change
performance, and the v1.0 numbers must be of the code that ships (and a benchmark run costs
the owner's screen time, so it should run once, last). v1.0 gate order: audit -> drop the
vendored eframe -> the slow-CPU box -> full benchmark.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** skipping namcap on the built package between packaging changes misses
  nothing. **Would break if:** a dependency's soname changes on an Arch update without any
  change here - the owner's next build would still run, and namcap at the next minor
  milestone catches it. **DESIGN bet:** D-062.

## How to verify
- `git tag -n1 v0.6.4` -> 1cdb542; DESIGN D-062, D-063; TASKS T-030; ROADMAP v1.0 order.