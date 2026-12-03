// Stage 0.8: macOS's Documents permission. Built as a tiny app; the app reads a test file in ~/Documents,
// then starts its helper (standing in for the core) which does the same. Each writes one line to OUT.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <errno.h>
#include <fcntl.h>
#include <unistd.h>
#include <dirent.h>
#include <spawn.h>
#include <sys/wait.h>
#include <mach-o/dyld.h>
#include <time.h>
#ifndef STAMP
#define STAMP "v1"
#endif
extern char **environ;
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec / 1e9; }

static void check(const char *who, FILE *out) {
    char dir[1024], file[1100]; snprintf(dir, sizeof dir, "%s/Documents/localsmith-tcc-test", getenv("HOME"));
    snprintf(file, sizeof file, "%s/a.txt", dir);
    double t = now(); DIR *d = opendir(dir); int le = errno; if (d) closedir(d);
    double t1 = now(); int fd = open(file, O_RDONLY); int oe = errno; char buf[64] = {0};
    if (fd >= 0) { read(fd, buf, sizeof buf - 1); close(fd); }
    buf[strcspn(buf, "\n")] = 0;
    fprintf(out, "%s %s pid=%d: list=%s (%.1f s) read=%s (%.1f s) \"%s\"\n", STAMP, who, getpid(), d ? "ok" : strerror(le), t1 - t,
            fd >= 0 ? "ok" : strerror(oe), now() - t1, buf);
    fflush(out);
}

int main(int argc, char **argv) {
    const char *outp = "/private/tmp/localsmith-tcc/result.txt";
    FILE *out = fopen(outp, "a"); if (!out) return 1;
    if (argc > 1 && !strcmp(argv[1], "helper")) { check("helper", out); return 0; }
    check("app", out);
    char me[1024]; uint32_t n = sizeof me; _NSGetExecutablePath(me, &n);
    char helper[1100]; snprintf(helper, sizeof helper, "%s", me); char *slash = strrchr(helper, '/'); strcpy(slash + 1, "helper");
    char *args[] = {helper, "helper", NULL}; pid_t pid;
    if (posix_spawn(&pid, helper, NULL, NULL, args, environ) == 0) waitpid(pid, NULL, 0); else fprintf(out, "%s spawn failed %d\n", STAMP, errno);
    return 0;
}
