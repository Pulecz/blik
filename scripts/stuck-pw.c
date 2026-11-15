/* T-323 (D-328): holds a libmpv core inside its pipewire audio start, where T-318's misses were held. Preloaded
   (LD_PRELOAD) into a blik whose cores take `ao=pipewire,null`, this pw_context_connect never returns, so the
   core's loop never runs again: the video suite's `stuckcore` part checks that such a core no longer holds
   blik's quit. Test use only; never shipped. Built by scripts/video-test.py:
     cc -shared -fPIC -O2 -o stuck-pw.so scripts/stuck-pw.c */
#include <stddef.h>
#include <unistd.h>

struct pw_context;
struct pw_properties;
struct pw_core;

struct pw_core *pw_context_connect(struct pw_context *context, struct pw_properties *properties,
                                   size_t user_data_size)
{
    (void)context;
    (void)properties;
    (void)user_data_size;
    for (;;)
        pause(); /* returns only on a signal the process catches: wait again */
    return NULL;
}
