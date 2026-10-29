# 0190 - B-30: peak memory and CPU per open and next on three boxes

- **Date:** 2026-10-29
- **Commits:** (this)
- **Tier:** 1 (filing a run; the code was journal 0187)
- **Decisions:** D-183 (T-123's split); bench_kit:D-091 (display only)
- **Done when:** T-123's: "the kit's run's numbers are in BENCHMARKS.md".

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What ran
bench_kit ran blik's own bench.py (96c1480, the binary built from 817c4fd's crates) on
testpc, z20 and laptop on 2026-10-26: the public formats, camera and sizes sets, 10 warm
runs each, `--next` on camera and sizes (bench_kit journal 0092). yoga3050 is retired; laptop
ran in its place. The numbers are BENCHMARKS "Peak memory and CPU per open and next ...
B-30". They were read again here from the kit's CSVs (a small reader in the session's
scratch, aggregate only): every warm median equals the kit's own table.

## The kit's ruling: display only
bench_kit:D-091 (the owner: "Display only for now"): a headless run does not stand in for
`open_vmhwm`, `open_cpu_ms`, `next_cpu_ms` or `next_vmhwm` until a parity pair on two days
passes each one. bench_kit:D-040 names none of them, and idle memory, the nearest kind, failed
parity on two clean days. So blik's headless numbers for these four rows stay a quick check,
never a result.

## What the numbers say
- blik's open peaks at 220-290 MiB on all three boxes, swayimg at 115-230.
- blik's open costs less CPU than swayimg's except on the sizes set on testpc and laptop.
- blik's next costs 50-140 MiB more than its open.
- The z20 laptop is where blik leads most: open 590 against swayimg's 1379 ms on camera, CPU
  675 against 3425 ms.

## The kit's three findings
1. **swayimg's sizes next on Intel** was never seen on z20 (15 of 15), and on laptop sway
   logged a failed DRM commit and page flip during it, after which the bench waited 21 min.
   It needs the Intel boxes: T-152, waiting on a kit run.
2. **bench.py wrote an unseen next as valid** (`valid=yes`, empty value; 10 warm rows on z20).
   A filter on `valid` alone counted them. bench.py's fault; fixed in the next commit.
3. **blik's `next_cpu_ms` near 0 on laptop's sizes** (median 10 ms). Read from the CSVs:
   on laptop blik's next is 35 ms on both sets (CPU 10 on sizes, 80 on camera); on testpc
   and z20 it is 103-118 ms at 185-240 ms CPU. Every run had the same 1.5 s dwell before the
   key, and testpc's sizes run 1 also read 10 ms. That fits a next picture decoded during
   the dwell on laptop and after the key elsewhere. Running blik alone is not it: testpc's
   10 ms run had swayimg in the same bench. The cause is UNVERIFIED: T-153.

## Assumptions and risks
- **Assumed:** the binary is 817c4fd's: the kit's `just bench-build` at 96c1480 rebuilt
  nothing, and 96c1480 changed docs only. **Would break if:** a stale binary from another
  tree sat in target/; the manifests name blik 0.6.51 with the package's features.
- **Risk:** T-153's reading (decoded before the key) is a pattern, not a measurement. If
  wrong, the 35 ms next on laptop has another cause, and testpc's 112 ms is not a missed
  read-ahead.

## How to verify
- BENCHMARKS row B-30 and its section; the CSVs under
  `~/tmp/bench-day-2026-10-26/{testpc,z20,laptop}/blik-b30*/image_viewer_organizator/bench/results/2026-10-26-*`.
