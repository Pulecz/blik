# 0133 - spike S19: a WebAssembly pixel filter (PASS for wasmtime)

- **Date:** 2026-10-11
- **Commits:** this commit (spikes/wasm_filter)
- **Tier:** 3 (spike S19)
- **Decisions:** D-143 (WASM plugins on wasmtime when they come; D-016 keeps them post-1.0)

> Plain English for an owner who does not read Rust fluently.

## What + why
You asked when WASM plugins could be spiked (D-139). The question was whether a filter written
by someone else, compiled to WebAssembly and run sandboxed inside blik, is fast enough and
light enough.

One blur filter was compiled two ways: into the program, and into a 23 KB `.wasm` module. The
module ran under two runtimes:
- **wasmtime** turns the module into machine code when it loads;
- **wasmi** interprets it.

The test frame was a 24-megapixel picture (96 MB). bench_kit's `cmdbench` timed 5 rounds. The
run waited until the media library organizer's checks had left the machine free.

**Results:**
- **Speed:** native 190 ms; wasmtime 350 ms in all (1.84x), with 13 ms of compiling and 12 ms
  of copying the picture in and out included; wasmi 3.75 s (20x).
- **Output:** byte for byte the same in all three.
- **Start:** no build starts slower when no plugin is loaded. The runtime is Rust code inside
  the program, unlike FFmpeg's 162 libraries in S17.
- **Weight:** wasmtime adds 11.3 MB to the stripped program, wasmi 2.4 MB.

The verdict is PASS for wasmtime. D-143 records that WASM plugins, when they come, use wasmtime
as an optional feature. The plugin contract is drafted in the RESULTS (O-9). In short, a plugin
sees only the pixels and its own settings: no files, no network, no clock. A plugin that saves
goes through blik's own file code, which never overwrites. D-016 still puts the runtime after
1.0 unless you rule otherwise.

## Key files walked
- `spikes/wasm_filter/filter.rs`: the blur, one source for both sides.
- `plugin/` (the `.wasm`: `alloc`, `process`); `host/` (native / wasmtime / wasmi / noop, the
  checksum).
- `bench.py` (cmdbench, waits for a free box), `RUN.md` (the bar before the run), `RESULTS.md`,
  `results/`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** one blur stands for pixel plugins. **Would break if:** a plugin is dominated by
  memory traffic or SIMD; wasmtime has 128-bit SIMD, the native build here used none either.
- **Assumed:** 11 MB is the price of wasmtime; feature trimming (no cache, no component model)
  may shave some. **DESIGN bet:** D-143.

## How to verify
`cargo build --release --target wasm32-unknown-unknown --manifest-path
spikes/wasm_filter/plugin/Cargo.toml`, `cargo build --release --manifest-path
spikes/wasm_filter/host/Cargo.toml`, `python -I spikes/wasm_filter/bench.py`.
