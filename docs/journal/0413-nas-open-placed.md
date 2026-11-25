# 0413 - blik's loss on the NAS placed: the shown file's whole read before its decode

- **Date:** 2026-11-25
- **Commits:** one per row, under "Commits by row" below
- **Tier:** 2
- **Decisions:** none new (the limit is stated in the README; the fix is T-386, the owner's)
- **Done when:** (T-371) the wait placed with blik's own stamps (the shown picture's read alone,
  then with the read-ahead off) on the NAS copies of B-87, a journal entry, and a fix row or a
  stated limit

> Plain English for an owner who does not read Rust fluently.

## What + why
B-87 (journal 0405) found blik loses more than the other viewers when the photos sit on the
NAS (sshfs): its open 32 ms slower than from the local disk, where qView lost 9 and swayimg 5,
and its grid's first screen 169 ms slower. blik's own decode stamp grew 43 -> 76 ms while its
CPU per open fell, so blik waited for reads. T-371 asked where.

blik's decode stamp covered the file's read and the decode together. blik now prints the read
apart: `read_ms` in its `--verbose` first-paint line (the part of `decode_ms` spent reading the
file), and bench.py records it as `blik_read_ms`. With it, on bench_kit's headless rig, blik
alone, the set's first photo (cc0-camera-01.jpg, 7.5 MB), ten opens from each copy taken in
turn (B-89):

- local: decode_ms 42.7-43.0 ms, of which read_ms 1.7;
- NAS: decode_ms 87.7-90.8, of which read_ms 46.0-49.2;
- the decode without the read: 41.0-41.2 local, 41.5-41.6 NAS - the same work;
- no read-ahead decode landed before the first paint (0 of 40 opens);
- the decode (its read first) starts 23-24 ms after blik's `main()` in both places, and the
  picture paints at 70 ms local, 118 ms NAS.

So the whole loss on an open is the shown file's read, done in one piece before the decode
starts. The read-ahead is not part of it: blik's prefetcher has one worker that takes the
picture on screen first and its neighbours only after (prefetch.rs's module notes), and its
stamps say the same. The UNVERIFIED lead in T-371 (the neighbours' reads sharing sshfs's channel
with the shown one) is wrong for the open.

Why the others lose less: they decode while the bytes arrive (a decoder that pulls the file in
pieces), so the network read overlaps the decode. A plain read of the same file from the NAS
takes 41-67 ms whole, while the first 64 KB of a streamed read arrive in 2.6 ms (a Python
read probe, B-89). Splitting the file into 2-8 parallel range reads does not speed it up (28-34 ms
each way): the link (about 160-230 MB/s through sshfs here) is the bound, not one request at a
time.

The grid's half: the gallery's files average 490 KB, and reading 100 of them from the NAS takes
1.0-1.25 s with 1, 6 or 12 readers (about 10 ms a file, 36-51 MB/s: each file's open is a round
trip over ssh). blik's grid there is read-bound, at the floor any viewer pays: B-87 had blik 402
and swayimg 401 ms from the NAS. Locally blik's grid is faster (233 against 403); on the NAS
both wait for the same files. That is a stated limit, not a fix.

Two outcomes:
- **A fix row, T-386 (S, the owner's yes first):** blik is given the shown file's path on its
  command line before anything else, yet its read starts only at 23 ms, after the config, the
  folder scan and the window's creation. Reading those bytes on a thread from `main()` and
  handing them to the first decode would overlap the network read with blik's own start; on
  this NAS that could hide up to about 23 ms of the 46-49 ms (UNVERIFIED until built and
  measured); locally it changes nothing measurable (the read is 1.7 ms). A decoder that streams
  the read (the others' way) would hide more but is a second JPEG path or a new crate (not
  opened; mapping the file into memory instead is refused: a file changed on the NAS during
  the decode kills the process with SIGBUS, the lesson of T-202).
- **A stated limit (README):** on a network mount an open waits for the shown file's whole read
  (46 ms for a 7.5 MB photo over this sshfs); the next picture is read ahead as usual; the
  grid's first screen waits for its files' reads like any viewer's.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A wall time split by stamps.** `Instant::now()` before the read and the elapsed time right
  after it give `read_ms`; the same clock's time at the decode's end gives `decode_ms`. The
  difference is the CPU's own decode, which is the same from either disk (41 ms), so the place
  of the wait is read off the numbers, not guessed.
- **FUSE and sshfs.** sshfs shows a folder on another machine as a local folder: every open and
  read goes over one ssh connection. Without its `kernel_cache` option the page cache is
  dropped at each open, so even a file just read is fetched again.

## Key files walked
- `crates/blik-core/src/prefetch.rs` - `Ready::read_ms`, set in `decode_entry` right after
  `Source::read_bytes`.
- `crates/blik/src/main.rs` - `note_first_paint` prints `read_ms`.
- `bench/bench.py` - `blik_read_ms` beside `blik_decode_ms`.
- `scripts/nas-open-stamps.py` - NEW: the stamps per place on the headless rig (B-89).

## Assumptions + risks (the postmortem ledger)
- **Assumed:** the NAS link and sshfs behave as in B-87 (one NAS, one network, sshfs only).
  **Would break if:** an NFS or SMB mount, or sshfs with several connections (`max_conns`),
  reads at another speed or per-file cost (UNVERIFIED, not measured).
- **Assumed:** the box's load (load1 4-5, a browser) moves the decode's CPU time, not the read.
  **Would break if:** the read itself were CPU-bound here (the decode-without-read numbers
  agree to 0.5 ms between places, so it is not).
- **Assumed:** the first file is representative (7.5 MB; the set's files are 5.4-15.5 MB).
  **Would break if:** a larger photo's read hid behind something else; the read grows with size.

## How to verify
- `python -I scripts/nas-open-stamps.py target/release/blik 10` on the headless rig, after
  `python -I scripts/rig-preflight.py` (B-89; a 3-round rerun of the tracked script: local
  decode 41.4 / read 1.1, NAS 77.0 / 36.3, decode start 23 ms both).
- `blik --verbose PHOTO` prints `read_ms=` in its first-paint line.

## Results
B-89 in BENCHMARKS.md; the numbers above.

## Commits by row
- T-371: this commit
