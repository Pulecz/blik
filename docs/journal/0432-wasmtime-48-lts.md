# 0432 - wasmtime 48.0.11, its long-term line, and serde_json 1.0.157 for seventeen advisories

- **Date:** 2026-12-14
- **Commits:** `f0f7877` (to 51.0.1), `this commit` (to 48.0.11)
- **Tier:** 2
- **Decisions:** D-167 (the plugin engine this moves)
- **Done when:** `just deny` passes; `just test` and `just clippy-features` pass with the `wasm`
  feature; installed-test's plugin suite passes on the 0.6.134 package

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.134's release gate, `just deny`, failed on advisories published since 0.6.133: 14 against
wasmtime 49.0.7, the engine that runs blik's WASM plugins (D-167), 3 against serde_json 1.0.152,
and two crates (serde 1.0.229, pin-project-lite 0.2.17) withdrawn by their authors. Examples: a
plugin could make blik's process crash or read memory it should not (a stale stack limit, a
missing Spectre guard in `memory.copy`).

No 49.x release carries the fixes. The patched lines are 36.0.24, 48.0.11, 50.0.4 and 51.0.1.
Across every wasmtime advisory of 2025 and 2026 in the RustSec database, 36 and 48 are patched
each time, 49 only while it was among the two newest, and 24 no longer: wasmtime keeps a
long-term line every 12 majors (24, 36, 48) besides its two newest. The first commit moved the
pin to 51.0.1, on the wrong reading that 36 was the only long-term line; 51 drops out of the
patches when 53 ships, and the next advisory would then force another major jump. The pin is
now `=48.0.11`: one major back from 49, and its later fixes come as 48.0.x patches with no API
move, the way journal 0371 moved within 49.x.

Neither move needed a source change: blik's plugin host uses the core API only (`Engine`,
`Module`, `Store` with `StoreLimits`, `Linker`, `Caller`, `Memory`, `Trap`; `plugin.rs`), which
compiled unchanged on 48 and on 51.

serde_json goes to 1.0.157 within its version range, and the withdrawn crates to their next
releases, all through the lock file.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A yanked crate:** its author withdrew that version from crates.io; existing lock files still
  build with it, but `cargo deny` refuses it, since a yank usually means a broken or unsafe
  release.
- **The exact pin:** see journal 0371; it moves only by a decision like this one.
- **A long-term line:** a major version its project keeps patching after newer majors ship, so
  a user can take security fixes without taking API changes.

## Key files walked
- `crates/blik-core/Cargo.toml` - `wasmtime = "=48.0.11"`.
- `Cargo.lock` - wasmtime with its cranelift / pulley family, serde_json, serde, pin-project-lite.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 48 is a long-term line (from the advisories' patched ranges, not from wasmtime's
  own release notes). **Would break if:** a later advisory lists no 48.x fix; then the pin moves
  to the newest major, as f0f7877 did. **DESIGN bet:** D-167.
- **Assumed:** 48.0.11 behaves as 49.0.7 did for blik's plugins (fuel, memory limits, traps).
  **Would break if:** installed-test's plugin suite FAILs on the 0.6.134 package; `just test`'s
  27 plugin tests passed. **DESIGN bet:** D-167.

## How to verify
`just deny` (advisories ok); `just test` (793 passed); the release's installed-test picks the
plugin suite when wasmtime moves in Cargo.lock (T-351).
