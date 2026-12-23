/* A stand-in "app" for the scale's tests.
   helper hog <mb>      hold <mb> megabytes and wait
   helper spin          burn one core
   helper warmup <s>    burn one core for <s> seconds, then wait
   helper quit          exit at once with code 3
   helper family <mb>   start a child that holds <mb>, then wait too
   helper launcher <mb> start a child that holds <mb>, then exit at once
   helper args <file> ...  write the arguments it was given to <file>, then wait */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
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
    return 64;
}
