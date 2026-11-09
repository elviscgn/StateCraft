/* Benchmark-only LaunchServices entry point. The game executable is unchanged. */
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

int main(void) {
    char executable[PATH_MAX];
    uint32_t size = sizeof(executable);
    char *save = getenv("STATECRAFT_BENCH_SAVE");
    char *log = getenv("STATECRAFT_BENCH_LOG");
    char *pid = getenv("STATECRAFT_BENCH_PID");
    char *country = getenv("STATECRAFT_BENCH_COUNTRY");
    if (!save || !log || !pid || _NSGetExecutablePath(executable, &size) != 0)
        return 2;
    char *name = strrchr(executable, '/');
    if (!name || (size_t)(name - executable) + strlen("/statecraft") + 1 > sizeof(executable))
        return 2;
    strcpy(name, "/statecraft");
    int fd = open(log, O_WRONLY | O_CREAT | O_TRUNC, 0600);
    if (fd < 0 || dup2(fd, STDOUT_FILENO) < 0 || dup2(fd, STDERR_FILENO) < 0)
        return 2;
    if (fd > STDERR_FILENO) close(fd);
    FILE *file = fopen(pid, "w");
    if (!file) return 2;
    fprintf(file, "%d\n", getpid());
    fclose(file);
    setenv("RUST_LOG", "statecraft=info,bevy_render=warn,bevy_winit=warn", 1);
    char *args[] = {executable, "--measure", "--save-dir", save, NULL, NULL, NULL};
    if (country) { args[4] = "--focus-country"; args[5] = country; }
    execv(executable, args);
    perror("benchmark execv");
    return errno ? errno : 2;
}
