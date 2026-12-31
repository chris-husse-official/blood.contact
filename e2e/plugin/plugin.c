// What a trap in a library of Blood's does to a program: outside of Rust, the call fails; inside a closure that Rust calls,
// the program ends, because nothing may leave Rust's frames out.
#include <stdio.h>
#include <stdlib.h>
#include <sys/wait.h>
#include <unistd.h>
#include "plugin.h"

#define CHECK(what) if (!(what)) { printf("FAILED: %s\n", #what); return 1; }

// Whether the program ends inside `call`, with the code of a trap.
static int ends(uint64_t (*call)(void)) {
    fflush(stdout);
    pid_t child = fork();
    if (child == 0) {
        call();
        puts("still running");
        exit(0);
    }
    int status = 0;
    waitpid(child, &status, 0);
    return WIFEXITED(status) && WEXITSTATUS(status) == 101;
}

static uint64_t sum_too_far(void) { return plugin_sum(3); }

int main(void) {
    CHECK(plugin_sum(2) == 3 && blood_cdylib_last_trap() == 0);
    for (int round = 0; round < 1000; round++) {
        CHECK(plugin_read(5) == 0 && blood_cdylib_last_trap() != 0);
        CHECK(plugin_sum_then_read(5) == 0 && blood_cdylib_last_trap() != 0);
        CHECK(plugin_sum_then_read(1) == 5 && blood_cdylib_last_trap() == 0);
    }
    CHECK(plugin_panic() == 0 && blood_cdylib_last_trap() != 0);
    CHECK(plugin_sum(2) == 3 && blood_cdylib_last_trap() == 0);
    CHECK(ends(sum_too_far));
    CHECK(ends(plugin_panic_inside));
    puts("ok");
    return 0;
}
