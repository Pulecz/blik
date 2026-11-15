/* T-324: pw_thread_loop_stop that never returns, without libmpv. Each round starts THREADS threads at once; each
   runs mpv 0.41 ao_pipewire's sequence for a failed connect (pipewire_init_boilerplate's error path, then
   uninit): pw_init, a thread loop started, lock, pw_context_new, pw_context_connect (fails: no server where the
   client looks), pw_context_destroy under the lock, unlock, pw_thread_loop_stop, pw_thread_loop_destroy,
   pw_deinit. A round whose threads have not all finished within 5 s is a hang: it prints which step each
   thread is in and the process exits 3, so a debugger or a core dump can be taken. Run it with no PipeWire
   server reachable, e.g. XDG_RUNTIME_DIR pointing at an empty folder:
     cc -O2 -o pw-stop-repro scripts/pw-stop-repro.c $(pkg-config --cflags --libs libpipewire-0.3) -lpthread
     mkdir -p /tmp/empty-rt && XDG_RUNTIME_DIR=/tmp/empty-rt ./pw-stop-repro 500 */
#include <pipewire/pipewire.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>
#include <unistd.h>

#ifndef THREADS
#define THREADS 3 /* -DTHREADS=N: N clients at once */
#endif

static const char *const steps[] = {"start",   "pw_init",            "loop started", "connect failed",
                                    "unlocked", "pw_thread_loop_stop", "loop destroyed", "done"};
static _Atomic int step[THREADS];
static pthread_barrier_t go;

static void *client(void *arg)
{
    int k = (int)(long)arg;
    pthread_barrier_wait(&go); /* the THREADS starts within microseconds, as three libmpv cores' audio starts */
#ifndef ONE_INIT /* -DONE_INIT: pw_init once in main, never pw_deinit; the threads only start and stop loops */
    pw_init(NULL, NULL);
#endif
    step[k] = 1;
    struct pw_thread_loop *loop = pw_thread_loop_new("pw-stop-repro", NULL);
    if (!loop || pw_thread_loop_start(loop) < 0) {
        fprintf(stderr, "thread %d: no thread loop\n", k);
        exit(2);
    }
    step[k] = 2;
#ifdef SETTLE_US /* -DSETTLE_US=N: wait N us after the start, so the loop thread is in its loop before the stop */
    usleep(SETTLE_US);
#endif
    pw_thread_loop_lock(loop);
#ifndef NO_CONNECT /* -DNO_CONNECT: the thread loop started and stopped, no context, no connect */
    struct pw_context *context = pw_context_new(pw_thread_loop_get_loop(loop), NULL, 0);
    struct pw_core *core = context ? pw_context_connect(context, NULL, 0) : NULL;
#else
    struct pw_context *context = NULL;
    struct pw_core *core = NULL;
#endif
    if (core) {
        fprintf(stderr, "thread %d: a PipeWire server answered: run it with none reachable\n", k);
        exit(2);
    }
    step[k] = 3;
    if (context)
        pw_context_destroy(context); /* under the lock, as ao_pipewire does */
    pw_thread_loop_unlock(loop);
    step[k] = 4;
    step[k] = 5;
    pw_thread_loop_stop(loop);
    pw_thread_loop_destroy(loop);
    step[k] = 6;
#ifndef ONE_INIT
    pw_deinit();
#endif
    step[k] = 7;
    return NULL;
}

int main(int argc, char **argv)
{
    int rounds = argc > 1 ? atoi(argv[1]) : 100;
#ifdef ONE_INIT
    pw_init(NULL, NULL);
#endif
    for (int r = 1; r <= rounds; r++) {
        pthread_t t[THREADS];
        pthread_barrier_init(&go, NULL, THREADS);
        for (int k = 0; k < THREADS; k++) {
            step[k] = 0;
            pthread_create(&t[k], NULL, client, (void *)(long)k);
        }
        struct timespec t0, now;
        clock_gettime(CLOCK_MONOTONIC, &t0);
        for (;;) {
            int done = 0;
            for (int k = 0; k < THREADS; k++)
                done += step[k] == 7;
            if (done == THREADS)
                break;
            clock_gettime(CLOCK_MONOTONIC, &now);
            if (now.tv_sec - t0.tv_sec >= 5) {
                printf("round %d of %d: HUNG after 5 s:", r, rounds);
                for (int k = 0; k < THREADS; k++)
                    printf(" thread %d in '%s';", k, steps[step[k]]);
                printf("\n");
                fflush(stdout);
                return 3;
            }
            usleep(1000);
        }
        for (int k = 0; k < THREADS; k++)
            pthread_join(t[k], NULL);
        pthread_barrier_destroy(&go);
    }
    printf("%d rounds, no hang\n", rounds);
    return 0;
}
