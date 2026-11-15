/* T-324 / D-329: mpv's ao_sdl lets two libmpv players of one process into SDL's audio start at once. Each round
   creates CORES players with `ao=sdl,null` and starts a file in all of them within microseconds; ao_sdl.c checks
   SDL_WasInit(SDL_INIT_AUDIO) and then calls SDL_InitSubSystem with nothing locked between them, so two players
   can both pass the check. With no PipeWire server reachable (SDL3's pipewire backend fails and is torn down)
   one of them can hang for good. A round whose players have not all reached playback-restart within 10 s is a
   hang: it prints the round and aborts, so a debugger or the core dump holds every thread (a destroy would wait
   on the hung player). Under gdb: gdb -batch -ex run -ex 'thread apply all bt' --args ./mpv-sdl-race 1000
   The file is lavfi's sine source, so no sample is needed. With LOGDIR set, player k logs to LOGDIR/player-k.log.
     cc -O2 -o mpv-sdl-race scripts/mpv-sdl-race.c $(pkg-config --cflags --libs mpv) -lpthread
     mkdir -p /tmp/empty-rt && XDG_RUNTIME_DIR=/tmp/empty-rt ./mpv-sdl-race 1000 */
#include <mpv/client.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

#define CORES 3
static mpv_handle *player[CORES];
static _Atomic int state[CORES]; /* 0 waiting, 1 played, 2 gave up (an end or shutdown event) */
static pthread_barrier_t go;

static void *run(void *arg)
{
    int k = (int)(long)arg;
    const char *cmd[] = {"loadfile", "av://lavfi:sine=duration=5", NULL};
    pthread_barrier_wait(&go); /* the loads within microseconds of each other */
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
        fprintf(stderr, "mpv-sdl-race: option %s=%s refused\n", key, val);
        exit(2);
    }
}

int main(int argc, char **argv)
{
    int rounds = argc > 1 ? atoi(argv[1]) : 100;
    const char *logdir = getenv("LOGDIR");
    for (int r = 1; r <= rounds; r++) {
        pthread_t t[CORES];
        for (int k = 0; k < CORES; k++) {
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
            if (mpv_initialize(player[k]) < 0) {
                fprintf(stderr, "mpv-sdl-race: mpv_initialize failed\n");
                return 2;
            }
            state[k] = 0;
        }
        pthread_barrier_init(&go, NULL, CORES);
        for (int k = 0; k < CORES; k++)
            pthread_create(&t[k], NULL, run, (void *)(long)k);
        struct timespec t0, now;
        clock_gettime(CLOCK_MONOTONIC, &t0);
        for (;;) {
            int waiting = 0;
            for (int k = 0; k < CORES; k++)
                waiting += state[k] == 0;
            if (!waiting)
                break;
            clock_gettime(CLOCK_MONOTONIC, &now);
            if (now.tv_sec - t0.tv_sec >= 10) {
                printf("round %d of %d: HUNG: %d of %d players never reached playback-restart in 10 s\n", r,
                       rounds, waiting, CORES);
                fflush(stdout);
                abort();
            }
            usleep(1000);
        }
        for (int k = 0; k < CORES; k++) {
            pthread_join(t[k], NULL);
            if (state[k] != 1) {
                printf("round %d: player %d ended without playing\n", r, k);
                return 2;
            }
            mpv_terminate_destroy(player[k]);
        }
        pthread_barrier_destroy(&go);
    }
    printf("%d rounds, no hang\n", rounds);
    return 0;
}
