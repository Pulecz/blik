# 0374 - Spike S35 PASS: libjxl in a module opened at the first JPEG XL

- **Date:** 2026-11-24
- **Commits:** this entry's commit (spike: spikes/jxl_module/)
- **Tier:** 3 (spike S35)
- **Decisions:** D-338, DESIGN 37
- **Done when:** RESULTS.md has `Verdict:`. PASS needs:
  - (1) the binary starts and decodes with the module present;
  - (2) with libjxl hidden, the binary starts and prints the paused line naming libjxl;
  - (3) the decode time through the module equals the linked build's within noise.

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On 2026-11-20 libjxl's upgrade removed the library blik 0.6.112 was linked against, and blik
did not start at all (POSTMORTEM 2026-11-20). DESIGN 37 moves libjxl into a separate module
that blik opens only when it meets its first JPEG XL. Then a missing libjxl pauses JPEG XL
alone. Before any app code, the spike asked whether that shape works and what it costs.

It works:
- **Byte for byte.** A test program with no libjxl in its list of needed libraries decoded
  blik's eight JPEG XL test files through the module, byte for byte as the linked build does.
- **Paused, not stopped.** With a module that asks for a libjxl the system does not have,
  the program printed "JPEG XL paused: libjxl.so.0.99: cannot open shared object file ..."
  and finished normally.
- **No speed cost.** Decodes through the module were within 2.2 % of the linked build on 17
  MP pictures, with the lead swapping between rounds.
- **A faster start.** The program starts in 0.51 ms against the linked build's 1.40, because
  the loader no longer maps libjxl and its dependencies at every start.

The run was on this PC, since testpc was held by another session until 14:30. RUN.md allows
it, and the comparison alternated builds on one pinned core.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **cdylib.** A Rust crate built as a C-style shared library (`.so`). Only functions marked
  `#[no_mangle] extern "C"` are visible from outside, with C's calling rules.
- **dlopen / dlsym.** The C calls that load a shared library while the program runs and look
  up a symbol in it by name. If the library or one it needs is missing, dlopen fails and
  `dlerror()` says which file. That text is the paused line.
- **A vtable.** A struct of function pointers the module hands out: decode and free. The host
  calls through it, so the two sides share only this struct's layout. The ABI number says
  which layout.
- **Who frees.** Each side has its own copy of Rust's standard library. A buffer the module
  allocates is therefore given back to the module's `free`, never dropped by the host.
- **catch_unwind.** A Rust panic must not cross a C boundary. Each entry point catches it and
  returns an error code (the spike's probe input checks this).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the profile keeps `panic = "unwind"`. **Would break if:** someone sets
  `panic = "abort"` in Cargo.toml; then a module panic kills blik instead of pausing JPEG XL
  (T-347 tests the probe in `just test`). **DESIGN bet:** D-338.
- **Assumed:** one build makes both the binary and the module, so their ABI numbers match.
  **Would break if:** a package ships an old module beside a new binary; the ABI check refuses
  it with the paused line. **DESIGN bet:** DESIGN 37.1.

## How to verify
`cargo build --release --manifest-path spikes/jxl_module/Cargo.toml`, then the commands in
RESULTS.md sections 1 and 2, and `bash run-timing.sh` from a folder holding the three build
outputs and `fixtures/`.
