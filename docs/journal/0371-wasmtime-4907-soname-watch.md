# 0371 - wasmtime 49.0.7 for eight advisories; a soname watcher before upgrades

- **Date:** 2026-11-20
- **Commits:** this entry's commits (T-350, then T-348)
- **Tier:** 2 (each over the tier 1 bound: Cargo.lock's 100 lines, the watcher's new script)
- **Decisions:** D-338 (the watcher), D-293 / T-293's rule (`just deny` passes before a release)
- **Done when:**
  - T-350: `just deny` passes, `just test` (the wasm feature's plugin tests) passes, and installed-test's
    plugin suite passes on the 0.6.113 package;
  - T-348: see its section.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why: wasmtime 49.0.7 (T-350)
The 0.6.112-2 rebuild ran `just deny`, which checks every crate in Cargo.lock against the RustSec
advisory database. It failed on eight new advisories against wasmtime 49.0.5, the engine that runs blik's
WASM plugins (D-167). Two examples:
- a plugin could make blik's memory grow without bound through empty writes;
- in some builds a plugin could make blik abort.

All eight are fixed from 49.0.6 on. 49.0.7 (2026-11-19) is the newest of the same line, so the pin moves
there. The change stays inside 49.0.x: no API change, and `just test`'s plugin tests pass unchanged. The
100 changed lines are the lock file: wasmtime comes with its cranelift / pulley family, which moves in step.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **An exact pin (`=49.0.7`).** Cargo would otherwise accept any compatible newer version at the next
  `cargo update`. blik pins wasmtime exactly because a WASM engine is part of the security surface (DESIGN
  34), so it moves only by a decision like this one.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 49.0.7 changes nothing blik's plugin host relies on. **Would break if:** installed-test's
  plugin suite FAILs on the 0.6.113 package. **DESIGN bet:** D-167.
