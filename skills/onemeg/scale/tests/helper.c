/* A stand-in "app" for the scale's tests.
   helper hog <mb>      hold <mb> megabytes and wait
   helper spin          burn one core
   helper warmup <s>    burn one core for <s> seconds, then wait
   helper quit          exit at once with code 3
   helper family <mb>   start a child that holds <mb>, then wait too
   helper launcher <mb> start a child that holds <mb>, then exit at once
   helper args <file> ...  write the arguments it was given to <file>, then wait
   helper burst <mb>    wait; on SIGUSR1 take <mb> megabytes for a moment, then give them back
   helper leak <mb>     wait; on SIGUSR1 take <mb> megabytes and keep them
   helper diehard       wait; on SIGUSR1 exit */
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <time.h>
#include <unistd.h>

static void hold(int mb) {
    size_t n = (size_t)mb * 1024 * 1024;
    volatile char *p = malloc(n);
    if (p) for (size_t i = 0; i < n; i += 256) p[i] = 1; /* touch every page so it is really held */
    for (;;) pause();
}

int main(int argc, char **argv) {
    const char *mode = argc > 1 ? argv[1] : "";
    int mb = argc > 2 ? atoi(argv[2]) : 0;
    if (!strcmp(mode, "hog")) hold(mb);
    if (!strcmp(mode, "spin")) for (volatile unsigned long i = 0;; i++) {}
    if (!strcmp(mode, "warmup")) {
        time_t end = time(NULL) + mb;
        for (volatile unsigned long i = 0; time(NULL) < end; i++) {}
        for (;;) pause();
    }
    if (!strcmp(mode, "quit")) return 3;
    if (!strcmp(mode, "family")) { if (fork() == 0) hold(mb); for (;;) pause(); }
    if (!strcmp(mode, "launcher")) { if (fork() == 0) hold(mb); return 0; }
    if (!strcmp(mode, "args") && argc > 2) {
        FILE *f = fopen(argv[2], "w");
        for (int i = 3; i < argc; i++) fprintf(f, "%s\n", argv[i]);
        fclose(f);
        for (;;) pause();
    }
    if (!strcmp(mode, "burst") || !strcmp(mode, "leak") || !strcmp(mode, "diehard")) {
        sigset_t set;
        int sig;
        sigemptyset(&set);
        sigaddset(&set, SIGUSR1);
        sigprocmask(SIG_BLOCK, &set, NULL);
        for (;;) {
            sigwait(&set, &sig);
            if (!strcmp(mode, "diehard")) return 0;
            size_t n = (size_t)mb * 1024 * 1024;
            volatile char *p = mmap(NULL, n, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
            if (p == MAP_FAILED) return 65;
            for (size_t i = 0; i < n; i += 256) p[i] = 1;
            if (!strcmp(mode, "burst")) {
                struct timespec t = {0, 400 * 1000 * 1000};
                nanosleep(&t, NULL);
                munmap((void *)p, n);
            }
        }
    }
    return 64;
}
