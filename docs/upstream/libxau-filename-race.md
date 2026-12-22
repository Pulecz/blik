# libXau: XauFileName() frees and refills one buffer of the whole process without a lock

For the owner to post, or not (H-155, T-523), as a new issue of libXau on freedesktop's GitLab:

https://gitlab.freedesktop.org/xorg/lib/libxau/-/issues/new

**Reported twice before, never fixed** (looked up 2026-12-22): bug 7588 of the old tracker (2006; closed in 2018 with all bugs
untouched for six years, asking for a new report where it still holds), and a patch series on the xcb list (March 2011)
that was not taken. The GitLab project has seven issues and none of them is this one, and `AuFileName.c` on master is
as in 1.0.12. So the text below brings no discovery but a test that shows the fault on every run. Nothing in it names
blik (D-127). blik itself is out of the fault's way since 0.6.149: it sets `XAUTHORITY` before its first thread (D-431,
journal 0512).

The title and the text are the two sections below; `sh scripts/upstream-section.sh docs/upstream/libxau-filename-race.md
Title` prints one, `... Description` the other. The numbers under Result are of the program extracted from this file
(2026-12-22, 32 hardware threads, eight starts at a time); journal 0512 counted 2 of 2000 with an earlier one that
forked its rounds.

## Title
XauFileName(): use after free when several threads call xcb_connect() at once

## Description
`XauFileName()` keeps its answer in one static buffer. When `XAUTHORITY` is not set, the first call allocates it, and
a call that finds it too small frees it and allocates a new one, with no lock (AuFileName.c, `buf` and `bsize`). Two
threads in there at once can both see `size > bsize`: the second frees the buffer the first is about to write into or
has already returned.

A program does not have to call `XauFileName()` to get there. `xcb_connect()` calls `XauGetBestAuthByAddr()`, which
calls it, and libpulse's client calls `xcb_connect()` when a context is made. So a program that never uses X itself,
and opens several PulseAudio streams from several threads at its start, is in it. That is how it was met: once SIGSEGV in
`realloc` in a libpulse thread, with the text of `$HOME/.Xauthority` standing in a freed block; and once glibc's abort
"malloc(): unaligned tcache chunk detected", where the first byte of the freed block had become zero (`snprintf` clears
it first), so the allocator's next pointer was wrong in its last byte.

This was reported in 2006 (https://bugs.freedesktop.org/show_bug.cgi?id=7588, closed in 2018 for its age) and again
with patches in 2011 (https://lists.freedesktop.org/archives/xcb/2011-March/006909.html and
https://lists.freedesktop.org/archives/xcb/2011-March/006921.html). The code is still the same in 1.0.12 and on
master.

### To reproduce
```c
/* Reports a data race on every start:
     cc -g -fsanitize=thread -o xaurace xaurace.c -lXau -lpthread && env -u XAUTHORITY ./xaurace
   Reports a use after free or a double free in about one start of 17:
     cc -g -fsanitize=address -o xaurace xaurace.c -lXau -lpthread
     for i in $(seq 100); do env -u XAUTHORITY ASAN_OPTIONS=detect_leaks=0 ./xaurace 2>&1 | grep ERROR; done */
#include <X11/Xauth.h>
#include <pthread.h>

#define THREADS 6
static pthread_barrier_t gate;

static void *ask(void *arg)
{
    pthread_barrier_wait(&gate);
    for (int i = 0; i < 50; i++)
        XauFileName();
    return arg;
}

int main(void)
{
    pthread_t t[THREADS];
    pthread_barrier_init(&gate, NULL, THREADS);
    for (int i = 0; i < THREADS; i++)
        pthread_create(&t[i], NULL, ask, NULL);
    for (int i = 0; i < THREADS; i++)
        pthread_join(t[i], NULL);
    return 0;
}
```

### Result
libXau 1.0.12 (Arch Linux libxau 1.0.12-1), glibc, gcc 16.2.1, x86_64:

| build | `XAUTHORITY` not set | `XAUTHORITY` set |
|---|---|---|
| `-fsanitize=thread` | data race in 100 of 100 starts | 0 of 100 |
| `-fsanitize=address` | memory error in 465 of 8000 starts | 0 of 4000 |

```
WARNING: ThreadSanitizer: data race
  Write of size 8 by thread T3:
    #0 vsnprintf
    #1 __snprintf_chk
    #2 XauFileName (libXau.so.6+0x148f)
  Previous write of size 8 by thread T2:
    #0 malloc
    #1 XauFileName (libXau.so.6+0x14c1)

ERROR: AddressSanitizer: heap-use-after-free
WRITE of size 106 thread T1
    #0 vsnprintf
    #1 __snprintf_chk
    #2 XauFileName (libXau.so.6+0x148f)
```

### Possible fix
A lock around the buffer would stop the crash, but the caller would still hold a pointer another thread may free. Two
ways that do not have this:
- The buffer is made once (`pthread_once`, or a compare and swap of the pointer) and a longer name gets a new buffer
  without the old one being freed. The name changes only if `HOME` does, so at most a few bytes are lost.
- A variant that writes into the caller's buffer, used by `XauGetBestAuthByAddr()` and `XauGetAuthByAddr()`, as the
  series of 2011 did.
