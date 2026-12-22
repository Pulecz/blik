# 0525 - two unexplained test failures were libXau's race, and a row that waited for nothing

- **Date:** 2026-12-22
- **Commits:** this commit; T-490 in 5259ad9 and 1489ccc
- **Tier:** 1
- **Decisions:** D-431 (libXau's buffer left alone), D-436 (wide colour)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
The owner asked why four rows were still open. Two of them said "wait until it happens again". It had happened, and
testpc had kept the evidence: a program that dies leaves a picture of its memory, a core dump. Nobody had looked.

**T-485, the mute part's broken pipe (2026-12-19).** The dump of 18:16:51 is that very blik, started with `mute.toml`
and two tiles. glibc stopped it: `malloc(): unaligned tcache chunk detected`. glibc keeps freed blocks of each size in
a list, and writes the address of the next one into the block itself. The list of 128-byte blocks was broken:
- the pointer read `0x7fdc70048502`, and the real next block stands at `0x7fdc700485b0`: only the last byte is wrong;
- the block it was read from holds libXau's file name now, `.../.Xauthority`, 116 letters, a 128-byte block;
- worked back, the byte written into that block was a zero. That is what C's `snprintf` does first.

So one thread had freed libXau's buffer while another began to write into it: T-522's race, seen from the other side.

**T-381, clipsync's second blik had no window (2026-11-24, parked).** testpc's log has a blik that aborted at
20:15:24, started with `clipsync-vo.toml`, the very start that failed. Its stack is the same, function for function:
mpv's `select` script reads a property (the sound devices, by the look of it) and an allocation finds the broken list.
Its memory is gone after four weeks, so here the stack is the evidence, not the byte.

Both are out of blik's way since 0.6.149, which sets `XAUTHORITY` before its first thread.

**T-460, wide colour on screen,** waited for egui, its row said. It does not have to (D-436; the trial is S36).

**T-490:** bench.py uses the kit's title-bar switch; two runs on the owner's screen, the title bars came back.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** T-381 is the same fault as T-485. **Would break if:** a blik dies in the allocator on 0.6.149 or later.
  A dump on testpc now says so by itself; T-522 then opens again.
- **Accepted:** the other parked rows (T-265, T-279, T-280, T-282, T-284) are pictures that came late or dark, not
  deaths. testpc's log has no more dumps of blik than these two and T-522's.

## Lesson
- After a program dies on a box, its dump is looked for the same day (`coredumpctl list` through the kit's
  `fleet.remote`), before a diagnostic is added and the row waits for the next time.
- A row's "waits on" is a claim with a date. It is checked when it is repeated.

## How to verify
`bench/scratch/core-t485/` (not in git): `info.txt`, `core.zst`, `info-1124.txt`.
