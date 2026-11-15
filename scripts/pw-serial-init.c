/* T-324: an arm of scripts/pw-hang-repro.py. Preloaded (LD_PRELOAD), it runs every pw_init and pw_deinit of the
   process under one mutex, through the real functions (dlsym RTLD_NEXT): if the hang in pw_thread_loop_stop needs
   two libmpv cores' pw_init / pw_deinit to overlap, the rounds with this library stop hanging. Test use only.
     cc -shared -fPIC -O2 -o pw-serial-init.so scripts/pw-serial-init.c -ldl */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

static void *real(const char *name)
{
    void *f = dlsym(RTLD_NEXT, name);
    if (!f) {
        /* libmpv dlopened RTLD_LOCAL (ctypes) keeps libpipewire out of the global scope RTLD_NEXT searches;
           by the first pw_init libmpv has loaded it, so NOLOAD finds that copy */
        void *h = dlopen("libpipewire-0.3.so.0", RTLD_NOW | RTLD_NOLOAD);
        f = h ? dlsym(h, name) : NULL;
    }
    if (!f) {
        fprintf(stderr, "pw-serial-init: no %s after this library\n", name);
        abort();
    }
    return f;
}

void pw_init(int *argc, char **argv[])
{
    void (*f)(int *, char **[]) = real("pw_init");
    fprintf(stderr, "pw-serial-init: pw_init serialized\n"); /* the round's log counts these */
    pthread_mutex_lock(&lock);
    f(argc, argv);
    pthread_mutex_unlock(&lock);
}

void pw_deinit(void)
{
    void (*f)(void) = real("pw_deinit");
    pthread_mutex_lock(&lock);
    f();
    pthread_mutex_unlock(&lock);
}
