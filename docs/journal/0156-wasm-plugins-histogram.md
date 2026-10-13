# 0156 - T-090 + T-098: the WASM plugin runtime, and the histogram as its first plugin

- **Date:** 2026-10-14
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-166 (the work order), D-167 (embedded plugins, `wasm` in the package
  only), D-160 / D-163 (the plugin line), D-143 (wasmtime, S19)
- **Done when (T-090):** DESIGN 14 extended with the contracts; a test plugin per contract
  built in the test suite; a crash or a hang in a plugin ends that call with a status line,
  never blik. **(T-098):** a unit test on a known frame (one colour, a ramp); the panel
  line.

> Plain English for an owner who does not read Rust fluently.

## What + why
You asked for the plugin runtime together with one small plugin, my choice (D-166). The
histogram was chosen because four later plugins use the same contract: a picture in, numbers
out.

**How it works** (DESIGN 14.1):
- **Build and ship:** blik's own plugins are small Rust crates in `plugins/`. When blik is
  built with the `wasm` feature, they are compiled to WebAssembly and put inside the blik
  binary (D-167). Your package carries the feature; a plain `cargo build` does not (+11.3
  MB).
- **Isolation:** a plugin gets a copy of the picture and nothing else: no files, no network,
  no clock. Each call runs in a fresh, sealed instance with a 256 MiB memory cap and a 2 s
  deadline. A plugin that crashes, hangs or grabs too much memory ends only that call; blik
  goes on.
- **Contracts:** measure (a picture in, numbers out), pixel (a picture in, the same picture
  changed, for viewing only) and metadata (EXIF fields in, a name or a badge out).
- **The histogram:** press `i`, and under the info lines a panel shows the picture's red,
  green and blue histograms. They come from a copy at most 512 px on its long side. The
  first one costs 11.6 ms, the compile of the plugin included; nothing is paid at start.
- **Switches:** `[plugins] wasm = false` turns every plugin off; `[plugins] histogram =
  false` turns this one off.

## Concepts explained
- **WebAssembly (WASM):** a portable machine code. blik compiles it again for the real CPU
  when a plugin is first used (wasmtime's Cranelift), so it runs near native speed (S19:
  1.84x native for a blur).
- **Epoch interruption:** wasmtime checks a counter while a plugin runs. A small watchdog
  thread, alive only during a call, bumps that counter when the deadline passes, and the
  plugin stops with a "trap". Between calls no thread runs, so idle CPU stays at 0 %.
- **Nested build:** blik-core's build script runs a second `cargo build` for the
  wasm32-unknown-unknown target. It needs Rust's WebAssembly standard library: on Arch, the
  `rust-wasm` package, a new makedepend.

## Key files walked
- `crates/blik-core/src/plugin.rs`:
  - `Runtime` with `measure` / `pixel` / `metadata` / `histogram`;
  - `guarded` (the watchdog), `instantiate` (the three imports, the memory cap), `shrink`;
  - tests: each contract and the imports; a crash, a hang and a memory hog; the histogram on
    one colour, a ramp and a big frame.
- `crates/blik-core/build.rs` - `build_plugins`: the wasm32 build into OUT_DIR.
- `plugins/histogram/src/lib.rs` - `alloc`, `measure` (768 counts, transparent pixels
  skipped).
- `crates/blik-core/src/config.rs` - `plugins_wasm`, `plugins_histogram`; test
  `plugins_wasm_and_histogram_parse`.
- `crates/blik/src/main.rs`:
  - the measurement before the overlay;
  - `draw_histogram`;
  - `wasm` in `--version`.
- `scripts/plugin-test.py` (`just plugin-test`): headless. `i` shows the three curves;
  either switch off shows none. 12 checks.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** a nested `cargo build` inside a build script works under makepkg too. **Would
  break if:** makepkg's environment (offline, `--frozen`, LTO flags) leaks into the wasm32
  build. The plugin crate has no dependencies, and blik drops RUSTFLAGS for it; the package
  build in H-70 proves it.
- **Assumed:** measuring on the window thread is fine: about 12 ms once per picture, only
  while the overlay is open. **Would break if:** a plugin needs much longer. Then calls move
  to a worker, like decoding (D-107).
- **Assumed:** the 2 s deadline and 256 MiB cap suit blik's own plugins. **Would break if:**
  the assess plugin (T-091) on a big picture needs more; then they become per-plugin
  settings.

## How to verify
- `just test` (the package's features, `wasm` included): the plugin and config tests.
- `BLIK=<a blik built with wasm> just plugin-test`: 12 checks in the headless sway.
- In the package: open a photo, press `i`, see three coloured curves under the info lines.

## Owner test (H-70, 2026-10-14, package 0.6.39-1)
The package built with `rust-wasm` (so the nested wasm32 build works under makepkg). plugin-test
passed 12/12 against the installed blik. `i` showed the three curves (the plugin ran 18 times,
no error), and none with `[plugins] histogram = false`. The owner: "y", "y", "all good".
Tagged v0.6.39.
