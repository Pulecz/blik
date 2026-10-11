# S19 - wasm_filter: RUN

## The risk this answers
T-077 (D-139, D-016, D-128, O-9): is a WebAssembly pixel plugin fast and light enough to be
blik's sandboxed path for other people's filters? Two runtimes:
- **wasmtime:** compiles the module to machine code (Cranelift) when it loads.
- **wasmi:** a small interpreter.

Both are measured against the same filter compiled into the program.

## What it runs
Agent, no display, generated data.
1. `filter.rs`: a 5-tap separable blur ([1 4 6 4 1] / 16) on RGBA, edges clamped. The same
   source is compiled into the host (native) and into `plugin/` (wasm32-unknown-unknown, Rust's
   own standard library, an `alloc` and a `process` export, 23 KB).
2. `host/`: a generated 6000 x 4000 RGBA frame (24 MP, 96 MB). Modes:
   - `native`;
   - `wasmtime` and `wasmi`: create the engine, compile, instantiate, copy the frame into the
     module's memory, run, copy it out;
   - `noop`: exits at once, for the start cost.

   Each prints its phases and a checksum of the result. The three checksums must be equal.
3. `python -I spikes/wasm_filter/bench.py`: bench_kit's `cmdbench`, n = 5 round-robin, a timed
   mark, started only when `marker.py` says the box is free:
   - native / wasmtime / wasmi;
   - `noop` of three host builds: no runtime, wasmtime only, wasmi only.
4. Weight: the three host builds stripped.

## PASS criterion (written before the timed run)
- One runtime does the 24 MP blur in <= 3x the native time, copies in and out included.
- Nothing is paid at start when no plugin is loaded: a host with the runtime linked starts
  within 2 ms of one without it (`noop`), since an engine is made only when a plugin loads.
- All three outputs are equal (checksum).

The binary weight is reported for the owner's ruling, not judged here.
