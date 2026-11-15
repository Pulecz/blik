# mpv issue: ao_sdl lets two libmpv players of one process into SDL's audio start at once

For the owner to post (H-155, T-324, D-329) on mpv's GitHub with the form "Report a Linux Issue":

https://github.com/mpv-player/mpv/issues/new?template=2_bug_report_linux.yml

Each section below is one box of the form, by its heading. The Log File box takes the three files in
~/tmp/blik_test/h155/ (player-0.log, player-1.log, player-2.log, from the libmpv v0.42.0 run below; checked:
no user, host or path names). Nothing here names blik (D-127). The program under "Reproduction Steps" is
extracted from this file and run in journal entry 0366.

## Title
ao_sdl: two libmpv instances in one process can both pass the SDL_WasInit check and hang or crash in SDL's audio init

## mpv Information
```
mpv v0.42.0 (libmpv built from the v0.42.0 release tarball, against libplacebo v7.387.0)
also: mpv v0.41.0 (Arch Linux mpv 1:0.41.0-7), FFmpeg n9.0.2
```

## Other Information
```
- Linux version: Arch Linux
- Kernel Version: 7.2.14-arch1-1
- GPU Model: not used (vid=no, audio only)
- Mesa/GPU Driver Version: not used
- Window Manager and Version: not used (no window); the session runs sway 1.12
- Source of mpv: Arch's mpv 1:0.41.0-7, and libmpv v0.42.0 built from the release tarball
- Latest known working version: none known; ao_sdl.c is byte-identical in v0.41.0, v0.42.0 and master
- Issue started after the following happened: several libmpv players started at once in one process,
  with no PipeWire server reachable, so every player falls through the audio outputs to ao=sdl
- SDL: sdl2-compat 2.32.74 over SDL3 3.4.10 (a git build, 3.4.10.r1030.g941dda1); libpipewire 1.6.11
```

## Reproduction Steps
ao_sdl's `init()` checks `SDL_WasInit(SDL_INIT_AUDIO)` (audio/out/ao_sdl.c:92) and then calls
`SDL_InitSubSystem(SDL_INIT_AUDIO)` (:99) with nothing locked between them, and `uninit()` calls
`SDL_QuitSubSystem` the same way. SDL's audio state is one per process, and SDL3's SDL_init.h says of
`SDL_InitSubSystem` "This function should only be called on the main thread", and of `SDL_WasInit` and
`SDL_QuitSubSystem` "This function is not thread safe". Two players whose audio starts at the same moment
can both pass the check and run SDL's audio init on two core threads at once.

The program below starts three players at once with `ao=sdl,null` on lavfi's sine source, so no sample file
is needed. A round whose players have not all reached playback-restart within 10 s aborts, so the core dump
holds every thread. Run it with no PipeWire server reachable, so SDL3's pipewire backend fails and is torn
down:

```c
/* cc -O2 -o sdlrace sdlrace.c $(pkg-config --cflags --libs mpv) -lpthread
   mkdir -p /tmp/empty-rt && XDG_RUNTIME_DIR=/tmp/empty-rt ./sdlrace 1000
   with LOGDIR=DIR set, player k logs to DIR/player-k.log */
#include <mpv/client.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

#define PLAYERS 3
static mpv_handle *player[PLAYERS];
static _Atomic int state[PLAYERS]; /* 0 waiting, 1 played, 2 ended without playing */
static pthread_barrier_t go;

static void *run(void *arg)
{
    int k = (int)(long)arg;
    const char *cmd[] = {"loadfile", "av://lavfi:sine=duration=5", NULL};
    pthread_barrier_wait(&go);
    mpv_command(player[k], cmd);
    for (;;) {
        mpv_event *ev = mpv_wait_event(player[k], -1);
        if (ev->event_id == MPV_EVENT_PLAYBACK_RESTART) {
            state[k] = 1;
            return NULL;
        }
        if (ev->event_id == MPV_EVENT_END_FILE || ev->event_id == MPV_EVENT_SHUTDOWN) {
            state[k] = 2;
            return NULL;
        }
    }
}

static void set(mpv_handle *h, const char *key, const char *val)
{
    if (mpv_set_option_string(h, key, val) < 0) {
        fprintf(stderr, "option %s=%s refused\n", key, val);
        exit(2);
    }
}

int main(int argc, char **argv)
{
    int rounds = argc > 1 ? atoi(argv[1]) : 100;
    const char *logdir = getenv("LOGDIR");
    for (int r = 1; r <= rounds; r++) {
        pthread_t t[PLAYERS];
        for (int k = 0; k < PLAYERS; k++) {
            player[k] = mpv_create();
            set(player[k], "config", "no");
            set(player[k], "terminal", "no");
            set(player[k], "vid", "no");
            set(player[k], "ao", "sdl,null");
            if (logdir) {
                char path[4096];
                snprintf(path, sizeof path, "%s/player-%d.log", logdir, k);
                set(player[k], "log-file", path);
                set(player[k], "msg-level", "all=v");
            }
            if (mpv_initialize(player[k]) < 0)
                return 2;
            state[k] = 0;
        }
        pthread_barrier_init(&go, NULL, PLAYERS);
        for (int k = 0; k < PLAYERS; k++)
            pthread_create(&t[k], NULL, run, (void *)(long)k);
        struct timespec t0, now;
        clock_gettime(CLOCK_MONOTONIC, &t0);
        for (;;) {
            int waiting = 0;
            for (int k = 0; k < PLAYERS; k++)
                waiting += state[k] == 0;
            if (!waiting)
                break;
            clock_gettime(CLOCK_MONOTONIC, &now);
            if (now.tv_sec - t0.tv_sec >= 10) {
                printf("round %d: %d of %d players never reached playback-restart in 10 s\n", r, waiting, PLAYERS);
                fflush(stdout);
                abort(); /* a destroy would wait on the hung player */
            }
            usleep(1000);
        }
        for (int k = 0; k < PLAYERS; k++) {
            pthread_join(t[k], NULL);
            if (state[k] != 1)
                return 2;
            mpv_terminate_destroy(player[k]);
        }
        pthread_barrier_destroy(&go);
    }
    printf("%d rounds, no hang\n", rounds);
    return 0;
}
```

## Expected Behavior
Each player either opens SDL audio or fails over to the next output (here `null`), and plays. A second
player of the same process gets "already initialized" and moves on, as the check intends.

## Actual Behavior
Within some tens of rounds, two players are inside SDL's audio init at once. Either both hang there for
good, or one crashes the process:

- hang, libmpv v0.42.0 (player-0 and player-1 stuck; their logs end at `[ao/sdl] requested format`,
  player-2 logged `[ao/sdl] already initialized` and played on `ao/null`):
  ```
  player A: pw_context_destroy < SDL3 < SDL3 < SDL3 < init < ao_init < ao_init_best < reinit_audio_filters_and_output
  player B: pw_global_destroy < pw_impl_factory_destroy < pw_impl_module_destroy < pw_context_destroy
            < SDL3 < ... < init < ao_init
  ```
- hang, v0.41.0: one player in `pw_thread_loop_destroy` < `pw_loop_destroy` < `pthread_cond_destroy`, called
  from SDL3; the other in `pthread_cond_wait` inside SDL3's pipewire code.
- crash (SIGSEGV), v0.42.0: one player in SDL3's `dlsym` while the other crashed in
  `pw_context_connect` < `pw_core_disconnect` < `pw_proxy_destroy` < libpipewire-module-protocol-native,
  called from SDL3 < init < ao_init.

Counts: v0.41.0, five runs of up to 1000 rounds: 2 hangs (rounds 37 and 1), 2 crashes, 1 run with no hang.
v0.42.0, six runs of up to 300 rounds: one hang with two players in SDL (round 37) and one crash with two
players in SDL. The other four were a single player in SDL3's ALSA backend (`snd_pcm_open` into
PipeWire's ALSA plugin), a separate libpipewire bug (PipeWire issue 5581, fixed in PipeWire master) that
ao_alsa can meet the same way.

ao_openal has the same shape: its "Not reentrant!" check of a static `ao_data` is not locked either.

A static mutex held across ao_sdl's check and `SDL_InitSubSystem` (and across `SDL_QuitSubSystem` in
`uninit`) would close it; that keeps "already initialized" for the second player.

## Log File
Attach player-0.log, player-1.log and player-2.log (the v0.42.0 hang above, `LOGDIR` set, `-v` level).

## Sample Files
None needed: the program plays `av://lavfi:sine=duration=5`.
