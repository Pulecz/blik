# 0512 - the name several players share

- **Date:** 2026-12-22
- **Commits:** this commit
- **Tier:** 2
- **Decisions:** D-431 (blik names `XAUTHORITY`)

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
0.6.148's one suite run on testpc lost blik once: SIGSEGV 25 ms after six tiles started, before any picture. The part passed 6
times of 6 when it ran again, so it is rare, and nothing on this path is new in 0.6.148.

**What the dump says.** The thread that died was PulseAudio's, inside `realloc`. The address it followed was no address but
letters, `.2bYYV1J`: a piece of a temporary folder's name. The freed block it came from held the whole text,
`.../blik-video-tiles/.Xauthority`. So somebody had written that name into memory already given back.

**Who writes it.** `XauFileName()` of libXau (1.0.12), the function that says where the X authority file is. It keeps its answer
in ONE buffer for the whole process, and frees and refills it with no lock. Every PulseAudio client asks for it as it
starts: libpulsecommon calls `xcb_connect`, that `XauGetBestAuthByAddr`, that `XauFileName`. Six players starting their sound
at once are six threads in it.

**Shown, not guessed.** A program with six threads that only call `XauFileName`, under AddressSanitizer: 2 of 2000 starts write
106 bytes into the freed name. With `XAUTHORITY` set, 0 of 2000. (Counting crashes alone showed 0 of 3000: the write
mostly lands where nothing is hurt, which is why it was never seen before.)

**What blik does.** Where `XAUTHORITY` is set, libXau answers from the environment and leaves the buffer alone. So blik sets it
first thing in `main`, before any thread, to the very name libXau would make: `$HOME/.Xauthority`. A name the user set stays.

**Who meets it.** Only a blik whose sound goes through PulseAudio's client, with several videos starting together: no PipeWire
server, as on the test rig, or `ao=pulse` in an mpv.conf. With PipeWire, Arch's usual, mpv takes its own output first.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** this write is what killed blik. The dump shows the name in the freed block, the program shows the write; the
  crash itself was not made to happen again. **Would break if:** a tile start dies in the allocator on 0.6.149 or later: then
  a second writer exists, and T-522 opens again.
- **Assumed:** a program blik starts (`open_with`) minds nothing: it gets the name it would have worked out itself.
- libXau's own fault stays; no report is written yet (T-523).

## How to verify
`cargo test -p blik --bin blik -- the_x_authority`; the tiles part of `scripts/video-test.py`.
