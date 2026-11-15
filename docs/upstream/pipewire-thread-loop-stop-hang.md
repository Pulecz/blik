# PipeWire: pw_thread_loop_stop() never returns when it follows pw_thread_loop_start() closely

The hang behind T-318 and T-324. **Already reported and fixed upstream:** it is PipeWire issue #5581,
https://gitlab.freedesktop.org/pipewire/pipewire/-/work_items/5581 (filed 2026-11-10 by another user, reached
through the PipeWire ALSA plugin, closed 2026-11-11). The fix is commit 2aee8b43836597661ab516721014d23753ce7608
on master, "thread-loop: avoid race between enter() and invoke()" (2026-11-11). It is not on the 1.6 branch
(12 commits past the 1.6.11 tag on 2026-11-15, none in thread-loop.c), so Arch's `libpipewire 1:1.6.11-1` has
the bug. A new issue would be a duplicate; the only upstream ask left is a backport to 1.6, the comment below
(H-155, the owner's account). Nothing here names blik (D-127).

## The bug, from the 1.6.11 sources
- `pw_thread_loop_stop()` (src/pipewire/thread-loop.c) queues `do_stop` with `pw_loop_invoke()`, then waits in
  `pthread_join()` for the loop thread. `do_stop` sets `running = false`.
- `loop_queue_invoke()` (spa/plugins/support/loop.c) reads `impl->thread` without the loop's lock. While the loop
  thread has not run `loop_enter()` yet, that is 0: the caller then runs the queued item itself, under the lock,
  and signals no wakeup to the loop.
- The loop thread can enter between that read and the caller's flush: it sees `running` still true, drops the
  lock in `loop_iterate()` and sleeps in `epoll_wait()`. The caller takes the lock, runs `do_stop`, and joins a
  thread that nothing will wake.
- The fix holds the loop's lock around the invoke in `pw_thread_loop_stop()`, so the loop thread cannot enter in
  between.

So the trigger is a stop within moments of the start: a client whose connect fails at once, such as mpv 0.41's
`ao_pipewire` (`pipewire_init_boilerplate` starts the loop, `pw_context_connect` fails where no server answers,
`uninit` stops the loop) or the PipeWire ALSA plugin's `snd_pcm_open()` (#5581's route).

## Measured here (libpipewire 1.6.11, kernel 7.2.14, x86_64, 32 hardware threads)
`scripts/pw-stop-repro.c` runs the client sequence in THREADS threads at once per round, a round being a hang
when its threads have not finished in 5 s; each arm is a separate run of at most 3000 rounds:
- 3 threads, mpv's sequence (pw_init per thread, a context, a failed connect, the stop): hung at rounds 589, 171,
  482;
- 3 threads, no context or connect (`-DNO_CONNECT`): hung at 184; at 30 with a live server reachable;
- 3 threads, no connect, pw_init once (`-DNO_CONNECT -DONE_INIT`): hung at 71, 173;
- 1 thread, no connect, pw_init once: hung at 770, 92;
- 1 thread, mpv's sequence: 3000 rounds twice, no hang (the failed connect gives the loop thread time to enter);
- `-DSETTLE_US=10000` (10 ms between the start and the stop), 1 thread and 3 threads: 3000 rounds twice each,
  no hang.

Through libmpv (`scripts/pw-hang-repro.py`, three cores per round, no server reachable):
- `ao=pipewire,null`: 8 hangs in 450 rounds; every backtrace has the stopper in `pw_thread_loop_stop` /
  `pthread_join` and the loop thread in `epoll_wait`. Holding every `pw_init` / `pw_deinit` under one mutex
  (`scripts/pw-serial-init.c`) changed nothing: 3 in 200 against 4 in 200.
- `ao=pulse,alsa,oss,jack,openal,sdl,sndio` (D-326's list, pipewire left out; ALSA's default device is the
  PipeWire plugin, pipewire-alsa): 1 of 200 rounds hung, in mpv's sdl output (two players in SDL3's audio
  start at once, a separate mpv bug: docs/upstream/mpv-ao-sdl-init-race.md, D-329). mpv's own alsa output met
  #5581 in none of 4800 opens (600 in that run, 600 with `alsa,null`, 3600 with `pulse,alsa,oss,jack,sndio`).
- SDL3's ALSA backend did meet it: with `ao=sdl,null` on libmpv v0.42.0 (`scripts/mpv-sdl-race.c`), 4 of 6
  hangs were one player in `snd_pcm_open` < PipeWire's ALSA plugin `_snd_pcm_pipewire_open` <
  `pw_thread_loop_stop`, the loop thread in `epoll_wait`: #5581's own route.

When Arch ships a libpipewire with 2aee8b43, the check is the pure-C arm that hangs fastest, twice:
```
cc -O2 -DTHREADS=3 -DONE_INIT -DNO_CONNECT -o pw-stop-repro scripts/pw-stop-repro.c \
    $(pkg-config --cflags --libs libpipewire-0.3) -lpthread
./pw-stop-repro 3000
```
`3000 rounds, no hang` both times means the fix is in.

## Comment for issue 5581
```
Also hit on 1.6.11 (Arch Linux, libpipewire 1:1.6.11-1), through mpv 0.41's ao_pipewire: several libmpv
players started in one process with no server reachable, `pw_context_connect` fails and `uninit` stops the
thread loop right after starting it. 8 of 450 rounds of three players left one player hung in
pw_thread_loop_stop / pthread_join, its loop thread in epoll_wait, as described above. A 10 ms wait between
pw_thread_loop_start and pw_thread_loop_stop makes it go away (0 hangs in 12000 rounds, against a hang every
30 to 800 rounds without), which fits the enter()/invoke() race the fix closes. The ALSA plugin route of this
issue showed up too, through SDL3's ALSA backend: snd_pcm_open < _snd_pcm_pipewire_open <
pw_thread_loop_stop (4 hangs in 6 runs of a three-player test).

Could 2aee8b43 ("thread-loop: avoid race between enter() and invoke()") go to the 1.6 branch? It is not there
yet, so the 1.6.x releases distributions ship still hang.
```
