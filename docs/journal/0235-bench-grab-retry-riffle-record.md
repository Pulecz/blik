# 0235 - A lost grab ends one run, not the batch (T-174); the riffle's record (T-175)

- **Date:** 2026-11-06
- **Commits:** (this commit); the done-whens 47245b6
- **Tier:** 2
- **Decisions:** D-183 (blik's bench is blik's script, bench_kit runs it), D-190
- **Done when (TASKS T-174):** a baseline grab that times out is retried once after a pause;
  a second timeout records that run invalid with its reason and the batch goes on to the
  next; a headless check with a grab made to time out.
- **Done when (TASKS T-175, agreed 2026-11-06), the bench part:** bench.py keeps blik's own
  per-picture lines of each riffle run beside the CSV (decode time per picture, read-ahead
  hit or miss, each picture shown; counts and timings only), plus the probe's per-picture
  change times for qView and swayimg. The rest (bench_kit's rerun of B-46 on the three
  screens, the cause named from those lines) waits on the kit.

> Plain English for an owner who does not read Rust fluently.

## What + why
The fleet's night (journal 0231) lost runs twice on z20 for a reason outside the viewers:
`grim`, the screen grabber the probe uses, gave no frame within 2 s right after a swayimg
run, and the error ended the whole batch. B-46 never ran qView's riffle on z20, and B-48's
15 runs were refused. A single slow grab now costs at most one run.

B-46 also found blik behind on the fleet's screens in the held-key riffle (182 and 190 of
236 keys on testpc and laptop, 16-19 pictures on z20), while it kept up headless (236 of
236, B-44). The CSV holds only each run's totals, which cannot say why. The new record keeps
each picture's numbers, so the kit's rerun can tell a slow decode from a missed read-ahead
from a screen that shows fewer frames.

## How it works
- **The retry (T-174).** Every probe grab goes through `Bench.grab`. On a timeout it logs
  the reason, waits 1 s and tries once more. A second timeout raises `GrabLost`. The open
  run's three callers go through `run_open_guarded`. It catches `GrabLost`, stops that run's
  viewer, sweeps the batch's own processes (by the batch token, never by name), checks the
  sandbox, writes one `open_t_map` row with valid=no and "run lost: <both reasons>", and the
  batch goes on with the next run. The preflight's empty-screen check prints a FAIL line
  instead of crashing.
- **The riffle record (T-175).** At the end of each riffle, one JSON line goes to
  `<csv>.riffle.jsonl`:
  - every viewer: the probe's change times, in ms after the key went down (a change is a
    new picture on screen as the probe sees it);
  - blik also gets two lists, read from its own `--verbose` output since the key went
    down. `landed` has one entry per finished decode: its time after key down, whether
    it was for the picture on screen (center = 1, the read-ahead had missed it), whether
    it decoded, and its decode ms. `showing` has one entry per picture blik put on screen,
    in order: its place in the list and its decode, scale and upload ms. The `showing`
    line carries the file's location; only the numbers are kept.

## Measured
- `just bench-test`: grab selftest ok (one timeout retried; two raise `GrabLost`; the guard
  writes the one invalid row, stops the viewer, sweeps, resumes the probe); riffle lines
  selftest ok (synthetic lines: the numbers kept, the location dropped).
- A headless smoke run (desktop, `bench.py --rig headless --viewers blik,swayimg,qview --set
  public-riffle --riffle --runs 1`, one warm riffle each; a check, not a benchmark, its files
  deleted): `<csv>.riffle.jsonl` got one line per viewer, 234 / 235 / 234 probe changes for
  blik / swayimg / qView; blik's part had 236 landed decodes, none for the picture on screen
  (no read-ahead miss headless), and 236 `showing` entries; no location in any line.

## Concepts explained
- **A custom exception class.** `GrabLost` is a named kind of error. Code that knows what to
  do with it (the per-run guard) catches it by name. Any other error still ends the batch as
  before, so a real bug is not hidden as a "lost run".

## Key files walked
- `bench/bench.py`: `GrabLost`, `Bench.grab`, `run_open_guarded`, `riffle_lines`,
  `run_riffle`'s record, `selftest_grab`, `selftest_riffle_lines`.
- `justfile`: `bench-test` runs the two new selftests.
- `bench/README.md`: the retry and the record.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** grim's timeouts on z20 are rare and short, so one retry after 1 s mostly
  recovers. **Would break if:** grim stays stuck; then each run is lost in turn, each row
  says why, and the kit's log shows the pattern.
- **Assumed:** blik's `landed` line keeps its form (`unix_ms=... id=... center=... ok=...
  decode_ms=...`). **Would break if:** it changes; the selftest pins the form.
- **Risk:** a riffle's lines are read from blik's stdout file from the byte where the hold
  began; a line still being written at the end is cut, so the last decode may be missing.

## How to verify
- `just bench-test`.
- The kit's rerun of the riffle on the three screens (the bench_kit handoff of
  2026-11-06).
