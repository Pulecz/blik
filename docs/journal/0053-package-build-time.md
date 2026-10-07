# 0053 - Package build time: where the two minutes go

- **Date:** 2026-10-07
- **Commits:** this commit
- **Tier:** 1 (one PKGBUILD line; the journal keeps the measurements)
- **Decisions:** D-071
- **Done when:** the clean build is measured stage by stage, and the change that the numbers
  support is in the PKGBUILD with its effect measured.

> Plain English for an owner who does not read Rust fluently.

## What + why
The owner's `makepkg -sirfc` of 0.6.6: 117 s wall, 2141 s CPU - "it seems to run on one
core". ds sped its build by raising `codegen-units` (ds TASK 0268, 94 s -> 49 s); blik
already runs with cargo's default of 16 units for release, so that lever does not exist
here. Instead every stage was measured with clean builds in a scratch target dir
(`cargo --timings`, makepkg's `-C force-frame-pointers=yes`, 32 threads):

| stage (clean) | wall | note |
|---|---|---|
| `cargo fetch` into a fresh CARGO_HOME (prepare) | 8.8 s | 445 crates, 275 MB |
| release build (build), cold file cache | 87.9 s | first run of the session |
| release build, warm | 45.3 s | the realistic number |
| release build, thin LTO off | 44.4 s | no gain; binary +0.4 MB |
| release build, mold linker | 43.4 / 49.2 s | no gain (noise) |
| test build (check), deps at opt-level 2 | 55.3 s | the second full dependency tree |
| test build, deps at opt-level 1 | 44.5 s | |
| test build, deps at opt-level 0 | 20.2 s | tests still run in 2.2 s |
| running the tests | 1.9 s | |

What the owner saw as "one core": the release build's last 18.6 s is a single cargo unit
(the `blik` binary: thin LTO + link), which LOOKS like one job - but it keeps ~23 of 32
cores busy (cargo's CPU samples). The cold first build is slower everywhere (unit time 608
s vs 284 s warm). Neither LTO nor the linker is the bottleneck; dropping either gains
nothing measurable.

The real cost is `check()`: it compiles all ~370 dependencies a second time in the dev
profile, and blik's dev profile optimizes dependencies at `-O2` so that `cargo run` is
usable (D-009). Tests do not need fast dependencies: at opt-level 0 the test build takes 20
s instead of 55, and the 204 tests still finish in about 2 s. The PKGBUILD's `check()` now
passes `--config 'profile.dev.package."*".opt-level=0'`; overflow checks and debug
assertions stay on, as the owner asked. `cargo run` and `make test` are unchanged.

Expected effect on the owner's package build: about 35 s less wall time (117 -> ~80 s) and
several hundred CPU-seconds less. Owner's next `makepkg -sircf` (2026-10-07, the 0.6.6
tree + this change): 80.4 s wall, 1072 s user, 1412% CPU - was 117 s / 2141 s. The 0.6.7
build: 109.6 s wall, 1078 s user, 1042% CPU - the same CPU work, the wall time depends on
what else the machine is doing.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no test depends on optimized dependency speed. **Would break if:** a future
  test encodes large images (AVIF at opt-level 0 is very slow) - keep test images small.
  **DESIGN bet:** D-071.
- **Assumed:** a warm machine is the realistic case. **Would break if:** builds usually run
  cold - then all stages are about 2x slower and still dominated by the two dependency
  trees. **DESIGN bet:** D-071.

## How to verify
- `sh <scratchpad>/test_variants.sh` (the scripts are not committed; the commands are in
  this entry's table): clean test builds at opt-level 2 / 1 / 0.
- Owner: the next `makepkg -sirfc` prints its time; compare with 117 s.

## Standard feedback
- Helped: rule 7 (grounded plans) - measuring before changing found that the obvious
  guesses (LTO, linker, codegen-units) were wrong.
