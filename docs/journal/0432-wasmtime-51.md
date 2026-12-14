# 0432 - wasmtime 51.0.1 and serde_json 1.0.157 for seventeen advisories

- **Date:** 2026-12-14
- **Commits:** `this commit`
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

No 49.x release carries the fixes. The patched lines are 36.0.24 (wasmtime's long-term line),
48.0.11, 50.0.4 and 51.0.1. wasmtime patches only its two newest majors and the long-term line;
52 is already at its release candidate, so 50 drops out of the patches when 52 ships. The exact
pin moves to `=51.0.1`, two majors up. It needed no source change: blik's plugin host uses the
core API only (`Engine`, `Module`, `Store` with `StoreLimits`, `Linker`, `Caller`, `Memory`,
`Trap`; `plugin.rs`), which compiled unchanged. The long-term line, 36, is 15 majors back.

serde_json goes to 1.0.157 within its version range, and the withdrawn crates to their next
releases, all through the lock file.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A yanked crate:** its author withdrew that version from crates.io; existing lock files still
  build with it, but `cargo deny` refuses it, since a yank usually means a broken or unsafe
  release.
- **The exact pin:** see journal 0371; it moves only by a decision like this one.

## Key files walked
- `crates/blik-core/Cargo.toml` - `wasmtime = "=51.0.1"`.
- `Cargo.lock` - wasmtime with its cranelift / pulley family, serde_json, serde, pin-project-lite.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 51.0.1 behaves as 49.0.7 did for blik's plugins (fuel, memory limits, traps).
  **Would break if:** installed-test's plugin suite FAILs on the 0.6.134 package; `just test`'s
  27 plugin tests passed. **DESIGN bet:** D-167.
- **Assumed:** the binary's size barely moves (+11.3 MB for wasmtime 49). **Would break if:** the
  package grows by megabytes; namcap and the package size at the release say.

## How to verify
`just deny` (advisories ok); `just test` (793 passed); the release's installed-test picks the
plugin suite when wasmtime moves in Cargo.lock (T-351).
