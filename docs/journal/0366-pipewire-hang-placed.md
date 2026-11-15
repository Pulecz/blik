# 0366 - The no-server audio hang placed: PipeWire's thread-loop race (fixed upstream) and mpv's ao_sdl race (T-324, D-329)

- **Date:** 2026-11-15
- **Commits:** (this commit)
- **Tier:** 2 (T-324's done-when; D-329 ruled by the owner the same day)
- **Decisions:** D-329 (openal and sdl leave the no-server `ao` list); D-326 (the list it changes); D-328 (the
  bounded close, still the net)
- **Done when:** a backtrace of the stuck thread names the call, and an upstream report for mpv or PipeWire is
  written in docs/upstream/ for the owner to post

> Plain English for an owner who does not read Rust fluently. Explain the WHY and the
> idioms; do NOT restate the commit diff.

## What + why
T-318 found that with no PipeWire server, one tile's core in about six hung in libmpv's pipewire audio start.
D-326 left pipewire out of the cores' `ao` list there, without knowing which call hung. T-324 placed it, and
found a second hang behind D-326's list.

**The first hang is PipeWire's, and PipeWire already fixed it.** A libmpv repro (scripts/pw-hang-repro.py,
three cores per round under gdb) hung 8 times in 450 rounds, always the same: the core in
`pw_thread_loop_stop` waiting to join the loop thread, the loop thread asleep in `epoll_wait`. A C program
with libpipewire alone (scripts/pw-stop-repro.c) hangs the same way. It needs no server, no context and only
one thread, but only when the stop comes right after the start: 10 ms between them and 12000 rounds gave no
hang. PipeWire 1.6.11's source shows why. The stop queues a "stop" item for the loop thread. While that thread
has not yet entered its loop, the caller runs the item itself and wakes nobody. If the loop thread enters at
that moment, it sleeps in its poll for good. Another user had reported this as PipeWire issue 5581 on
2026-11-10, and master fixed it the next day (commit 2aee8b43). The 1.6 branch Arch ships does not have the
fix yet. So there is nothing new to report; the upstream ask is a backport (H-155).

**The second hang is mpv's, and D-326's list reached it.** With no server, every core walks the whole list,
all of them at once. mpv's sdl output checks whether SDL audio is already started and then starts it, with
nothing locked between the two, so two cores can both pass the check. They then run SDL3's audio start side
by side, which hangs or crashes. D-326's list hung 1 of 200 rounds this way, and so did `sdl,null`. A C
program on libmpv alone (scripts/mpv-sdl-race.c) shows it on mpv 0.41.0 and on 0.42.0, built in the
scratchpad because Arch ships 0.41. mpv's openal output has the same unlocked check ("Not reentrant!"). The
owner ruled D-329: the no-server list is `pulse,alsa,oss,jack,sndio`, which hung 0 of 1200 rounds. The mpv
issue text is docs/upstream/mpv-ao-sdl-init-race.md (H-155).

ALSA stays in the list. On a pipewire-alsa box its default device is PipeWire's ALSA plugin, which is #5581's
own route, but mpv's alsa output met the bug in none of 4800 opens here. SDL3's own ALSA backend did meet it
(4 of the 6 hangs on 0.42.0), one more reason sdl goes. D-328's 2 s close keeps a stuck core from holding
blik's exit.

The done-when asked for a backtrace in bench_kit's rig. The libmpv repro on this PC gave it, with an empty
runtime folder standing in for the rig's missing server.

## Concepts explained (Rust / Wayland / GPU / terminal)
- **A check-then-act race:** "if not started, start" is two steps. Two threads can both see "not started"
  before either starts, and both start. A lock held across both steps makes them one.
- **A lost wakeup:** a thread asleep in `epoll_wait` wakes only when something writes to a file it watches.
  PipeWire's stop set the flag the loop checks but wrote to no such file, so the loop never looked at the flag
  again.
- **A core dump as a backtrace source:** the C repros `abort()` on a hang, so systemd keeps a core dump.
  `coredumpctl debug PID` opens it in gdb and `thread apply all bt` prints every thread, without running the
  program under gdb (gdb's slower thread starts hid the race: 1000 rounds, no hang).

## Key files walked
- `crates/blik/src/video.rs` - `AO_WITHOUT_PIPEWIRE` (the list, D-329) and `pipewire_down`'s note (the cause).
- `scripts/pw-stop-repro.c` - libpipewire alone, with arms `THREADS`, `NO_CONNECT`, `ONE_INIT`, `SETTLE_US`.
- `scripts/pw-hang-repro.py` - libmpv through ctypes under gdb; `PW_HANG_AO` picks the list.
- `scripts/pw-serial-init.c` - the ruled-out arm (every `pw_init` / `pw_deinit` under one mutex).
- `scripts/mpv-sdl-race.c` - libmpv alone, `ao=sdl,null`, three players at once.
- `docs/upstream/pipewire-thread-loop-stop-hang.md`, `docs/upstream/mpv-ao-sdl-init-race.md` - the two posts.

## Measured
libpipewire 1.6.11, this PC (32 threads), each arm a separate run of up to 3000 rounds, pw-stop-repro.c:
- 3 threads, mpv's sequence: hung at rounds 589, 171, 482. Without connect: 184, and 30 with a live server.
  Without connect, `pw_init` once: 71, 173. The doc's own extracted program: 63, 141.
- 1 thread without connect, `pw_init` once: hung at 770, 92, the doc's program at 107 (an earlier claim that
  two threads are needed was wrong). 1 thread, mpv's sequence: 3000 twice, no hang.
- `SETTLE_US=10000`, 1 and 3 threads: 3000 twice each, no hang.

libmpv, three cores per round, an empty runtime folder (pw-hang-repro.py):
- `ao=pipewire,null`: 8 hangs in 450 rounds; with `pw-serial-init.so` 3 in 200 against 4 in 200.
- D-326's list: 1 in 200 (SDL); `sdl,null`: 1 in 200 (SDL); `alsa,null`: 0 in 200;
  `pulse,alsa,oss,jack,sndio`: 0 in 200, then 0 in 1000.

mpv-sdl-race.c, `ao=sdl,null`:
- libmpv 0.41.0, five bare runs of up to 1000 rounds: 2 hangs (rounds 37, 1), 2 SIGSEGV, 1 clean; under gdb
  1000 clean.
- libmpv 0.42.0 (release tarball, libplacebo 7.387.0, built in 10 s): six runs of up to 300 rounds, one hang
  with two players in SDL3 (round 37), one SIGSEGV with two in SDL3, four single players in SDL3's ALSA
  backend in `pw_thread_loop_stop` (#5581).
- The issue's extracted program on 0.41.0: 2 SIGSEGV and a two-player hang (round 30) in 3 runs.

## Assumptions + risks (the postmortem ledger)
- **Assumed:** no box that lacks a PipeWire server has SDL or OpenAL as its only working audio. **Would
  break if:** such a box exists: blik's videos play silent there. Its own mpv.conf `ao=` brings them back.
  **DESIGN bet:** D-329.
- **Assumed:** mpv's alsa output stays as rare a route into #5581 as measured (0 in 4800). **Would break
  if:** a box where it is not: a core that never plays, with D-328 still bounding the exit.
- **Assumed:** PipeWire's fix ships as 2aee8b43 describes. **Would break if:** it does not reach Arch's
  1.6.x or 1.8. The check, when it does: `cc -O2 -DTHREADS=3 -DONE_INIT -DNO_CONNECT -o pw-stop-repro
  scripts/pw-stop-repro.c $(pkg-config --cflags --libs libpipewire-0.3) -lpthread`, then `./pw-stop-repro
  3000` twice prints `3000 rounds, no hang`. D-326 can stay after it; it costs nothing where no server
  answers.

## How to verify
- `cargo test -p blik --features heif,libwebp,wasm -- video::tests::the_audio_list` - the list without
  pipewire, openal and sdl.
- `PW_HANG_AO=pulse,alsa,oss,jack,sndio python -I scripts/pw-hang-repro.py OUT 200` - `0 of 200 rounds hung`.
- The two C programs, built as their headers say, with `XDG_RUNTIME_DIR` an empty folder.
