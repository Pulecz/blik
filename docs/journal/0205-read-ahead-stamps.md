# 0205 - blik says when each read-ahead decode lands; the bench counts them before its peak read (T-156)

- **Date:** 2026-11-03
- **Commits:** (this)
- **Tier:** 2
- **Decisions:** D-183 (the bench's peak read), B-36
- **Done when:** T-156's, as ruled 2026-11-03 (the owner: "Column + kit handoff"): `--verbose`
  prints one stamp per decode that lands (index, wall clock); bench.py writes per open run
  `open_ahead_done` (read-ahead decodes landed before the peak read); a headless formats batch on
  desktop fills it; bench_kit is asked by handoff for testpc's display run split by it (B-40).

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
On testpc, blik's peak memory when the formats set's first picture shows falls into two groups
per run (about 300-320 or 340-346 MiB, B-36), and 0.6.52 lands in the high one twice as often.
The lead: blik decodes the next pictures in the background (read-ahead), and the bench reads the
peak the moment the first picture is on screen. When a read-ahead decode (the list wraps, so a
31 MP PNG sits beside the first picture) finishes before that read, the peak includes it.

Nothing recorded which decodes had finished by then. Now blik under `--verbose` prints a line
each time a decode lands in its cache, with the wall clock and whether it was the picture on
screen or a read-ahead; the bench notes the wall clock of its peak read and counts the read-ahead
lines before it. Split by that count, testpc's two groups either line up with it (the race) or
not (the lead ruled out). desktop cannot show it: there the peak has one mode (B-36), and in the
fill check below the read-ahead landed about 70 ms after the first paint, after the read.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A hook on the worker thread:** the read-ahead runs on its own thread in blik-core, which
  prints nothing. blik hands it a small function (`set_on_landed`) that the worker calls after
  each decode lands; only a `--verbose` blik hands one over, so a normal run does no extra work.

## Key files walked
- `crates/blik-core/src/prefetch.rs` - `Landed`, `set_on_landed`, `publish` calls the hook after
  the cache is updated and before the window is woken; a unit test checks the centre comes first.
- `crates/blik/src/main.rs` - `blik: landed unix_ms=... id=... center=0|1 ok=0|1 decode_ms=...`.
- `bench/bench.py` - `landed_before`, the `open_ahead_done` row beside `open_vmhwm`.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** blik's wall clock and the bench's are the same clock (one box). **Would break
  if:** the bench ran on another machine than blik; it never does.
- **Assumed:** a line printed before the wake is in the bench's stdout file when the bench counts.
  Rust's stdout flushes at every newline, into a file too, and the bench counts only after its
  first-paint wait (`read_first_paint`, up to 2 s), so a decode that landed before the peak read
  is in the file by then. **Would break if:** blik's stdout were wrapped in a block buffer.
- **Risk:** testpc's run (B-40) is bench_kit's; until it reports, the cause stays open. (Superseded:
  B-40 reported, journal 0209: one mode on 0.6.54, the lead ruled out.)

## The test run (2026-11-03)
`just test` 468, `just test-minimal` 412, clippy 0 on both builds, `just fmt-check` clean. A
headless formats batch on desktop (`--rig headless --set formats --viewers blik --runs 5`), a fill
check only: the box carried other sessions' work (load1 17), so its numbers are not filed;
`open_ahead_done` 0 in all 6 runs, peak 187-191 MB; blik's lines: the centre landed 1 ms before
its first paint, the read-ahead 69 ms after.

## How to verify
- `blik --verbose PICTURE_DIR/a.jpg | grep landed` - one line per decode.
- A bench CSV of blik has an `open_ahead_done` row per open run.
