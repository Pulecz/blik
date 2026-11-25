# 0414 - The shown file read from main(): the NAS open 22 ms sooner

- **Date:** 2026-11-25
- **Commits:** one per row, under "Commits by row" below
- **Tier:** 2
- **Decisions:** D-370 (DESIGN 42)
- **Done when:** (T-386, DESIGN 42.4) `scripts/nas-open-stamps.py`, 10 rounds interleaved
  against 0.6.126 on the NAS copy of B-89's first photo: `read_ms` and the first paint each
  15 ms or more earlier (median); the local first paint within 3 ms of 0.6.126; every launch
  `preread=taken`

> Plain English for an owner who does not read Rust fluently.

## What + why
B-89 (journal 0413) placed blik's loss on the NAS: the open waits for the shown file's whole
read, and that read starts only 23-24 ms after blik's `main()`, after the config, the folder
scan and the window, although the file's name is on the command line from the start.

blik now starts reading that file on a thread of its own right after it has read its
arguments (D-370, DESIGN 42). When the first decode asks for the file's bytes it takes the
early read's result, waiting for the thread only if it is still reading. On a local disk the
read takes about a millisecond either way; on the NAS most of it now happens while blik loads
its config, lists the folder and opens its window.

Measured twice against 0.6.126's package (B-90), ten rounds each, both binaries in every
round, their order turned each round:
- NAS: the wait left at the decode (`read_ms`) 34.8 -> 4.3 and 35.0 -> 9.2 ms; the picture on
  screen at 102 -> 80 and 101 -> 79 ms after `main()`: 22 ms sooner in both runs;
- local: the first paint 68 -> 68 and 67 -> 66 ms (unchanged, as expected);
- every one of the 40 launches of the new build says `preread=taken`.

So the done-when holds. Two things to note. The NAS read was 35 ms on this day, not B-89's
46-49 ms (the same file and mount, read again at another hour), so 22 of today's 35 ms are
hidden. And with the early read, the first decode on the NAS starts 5-7 ms later (24 -> 31,
22 -> 27 ms): the likely reason is that the folder scan's own requests go over the same ssh
connection as the early read and queue behind its data (UNVERIFIED, not measured apart). That
is why the first paint gains 22 ms while the wait at the decode falls by 26-31.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A one-slot hand-over between threads.** `PreReadSlot` holds the file's name and the
  receiving end of a channel (`std::sync::mpsc`); the reading thread sends `std::fs::read`'s
  result into it. The first file read takes the slot's contents out under its lock and, when
  the names match, waits on the channel (`recv`). After that the slot is empty and a read pays
  one atomic load. If another file is read first, the slot is dropped, the thread's send
  fails, and its bytes are freed with it.
- **A struct and one static instance.** The slot is a type with methods; the process keeps one
  instance in a `static`. Tests build their own instance, because Rust runs a crate's tests as
  threads of one process, and a shared static would let one test take another's read
  (rust_lesson_learned's "state keyed by an instance's ids lives in that instance").
- **A name compare without a filesystem call.** `x.jpg` and `./x.jpg` are made absolute and
  their `.` parts dropped before comparing; asking the filesystem (a canonical path) would
  cost a round trip on the very mount this is for.

## Key files walked
- `crates/blik-core/src/source.rs` - `PreReadSlot`, `preread`, `preread_state`, and
  `Source::read_bytes` taking the slot for a `Source::File`.
- `crates/blik/src/main.rs` - the start right after the arguments, for a plain viewer start on
  one picture file; `preread=` in the `--verbose` first-paint line.
- `scripts/nas-open-stamps.py` - several binaries, interleaved, with their `preread=` words.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the first file read is the shown one (the read-ahead takes the picture on
  screen first, prefetch.rs). **Would break if:** another file were read first: the slot is
  dropped and the shown file read again, as before (`preread=unused` says so).
  **DESIGN bet:** D-370.
- **Assumed:** a file changed between the early read and the decode is the same case as one
  changed just after a read. **Would break if:** a tool replaced the file in those few
  milliseconds and expected blik's first picture to be the new one (the folder watch then
  reloads it, T-326).
- **Assumed:** sshfs here stands for network mounts. **Would break if:** an NFS or SMB mount
  reads with another per-request cost (not measured).

## How to verify
- `python -I scripts/rig-preflight.py`, then `python -I scripts/nas-open-stamps.py
  bench/scratch/pkg-0.6.126/usr/bin/blik,target/release/blik 10` (the NAS mounted; B-90).
- `blik --verbose PHOTO` prints `preread=taken` at the end of its first-paint line.
- `cargo test -p blik-core --lib source::` (the slot's four tests).

## Results
B-90 in BENCHMARKS.md; the numbers above.

## Commits by row
- T-386: this commit
