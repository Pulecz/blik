# 0209 - B-40: testpc's formats open peak is one mode on 0.6.54; the read-ahead lead is ruled out (T-156)

- **Date:** 2026-11-05
- **Commits:** (this)
- **Tier:** 1 (a benchmark filed from bench_kit's handoff)
- **Decisions:** B-36, B-40, D-214
- **Done when:** T-156's: "the cause is stated or the lead ruled out" (its blik part, the
  stamps and the `open_ahead_done` column, done in journal 0205).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On testpc's screen, blik 0.6.51 and 0.6.52 had two values for their peak memory when the
formats set's first picture shows: about 300-320 MiB in some runs, 340-346 MiB in others (B-36).
The lead was a race: a read-ahead decode that finishes before the bench reads the peak adds its
picture to it. Journal 0205 made blik say when each decode lands and the bench count the
read-ahead ones before its read, and bench_kit was asked to run testpc's screen again, split by
that count (image_viewer_organizator:B-40).

bench_kit's run (its journal 0112; testpc's own screen, 2026-11-03 13:48-13:49, blik 0.6.54 at
809ad50, the formats set, blik alone, 20 runs plus a warm one; 315 image checks, all valid;
foreign busy cores 0.65 mean, like B-36's 0.35-0.71):
- every one of the 21 open runs had a read-ahead decode landed before the peak read;
- the peak has one mode: median 307.9 MiB, range 306.4-309.8 MiB; no run near 340.

If the race made the high mode, those runs would all sit in it. None does, so on 0.6.54 a
read-ahead landing before the read does not raise the peak by B-36's 20-26 MiB. The lead is
ruled out and T-156 is done. The high mode itself did not come back.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **Two modes:** when repeated runs of the same thing gather around two values, not one, some
  condition differs between the runs. Finding a per-run fact that lines up with the groups names
  the condition; a fact present in every run of one group only rules it out.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** 0.6.54 tells about B-36's builds. **Would break if:** the high mode needed
  something 0.6.54 no longer has; the base moved too, about 320 -> 308 MiB. The lead for that,
  UNVERIFIED: libmpv is no longer linked at the start (D-214; journal 0202 measured 39 MB less
  peak headless). A 0.6.52 rerun would need the T-156 stamps built into it; not asked.
- **Risk:** the high mode returns on a later build; then it is a new row with a new lead, and
  bench.py's `open_ahead_done` column stays to rule this one out again.

## How to verify
- The CSV stays on desktop (bench_kit's run):
  `~/tmp/bench-2026-11-03-midday/testpc/blik-b40/image_viewer_organizator/bench/results/2026-11-03-testpc-public-formats-b40.csv`
  - the `open_vmhwm` and `open_ahead_done` rows per run.
