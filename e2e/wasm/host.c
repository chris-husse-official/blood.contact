/* What a program for wasm32-wasip1 imports, for one that wasm2c has turned into C: the name of the module is
 * `prog`. It has the arguments of the native program, no environment and no files but 0, 1 and 2. */
#include "prog.h"
#include "wasm-rt-impl.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/random.h>
#include <time.h>
#include <unistd.h>

enum { WASI_SUCCESS = 0, WASI_BADF = 8, WASI_FAULT = 21, WASI_INVAL = 28, WASI_IO = 29, WASI_NOSYS = 52, WASI_SPIPE = 70 };

struct w2c_wasi__snapshot__preview1 {
    w2c_prog *prog;
    int argc;
    char **argv;
};
typedef struct w2c_wasi__snapshot__preview1 Wasi;

/* The `len` bytes at `at` of the program's memory, or NULL if it does not have them. */
static u8 *bytes(Wasi *w, u32 at, u64 len) {
    wasm_rt_memory_t *m = w2c_prog_memory(w->prog);
    return at <= m->size && len <= m->size - at ? m->data + at : NULL;
}

static u32 load(const u8 *at) {
    u32 n;
    memcpy(&n, at, 4);
    return n;
}

static u32 put(Wasi *w, u32 at, const void *from, u32 len) {
    u8 *to = bytes(w, at, len);
    if (!to) return WASI_FAULT;
    memcpy(to, from, len);
    return WASI_SUCCESS;
}

/* `read` or `write` for the `count` pieces of memory at `pieces`. */
static u32 transfer(Wasi *w, u32 fd, u32 pieces, u32 count, u32 done, int writes) {
    if (fd > 2) return WASI_BADF;
    u32 total = 0;
    for (u32 i = 0; i < count; i++) {
        u8 *piece = bytes(w, pieces + 8 * i, 8);
        if (!piece) return WASI_FAULT;
        u32 len = load(piece + 4);
        u8 *data = bytes(w, load(piece), len);
        if (!data) return WASI_FAULT;
        for (u32 at = 0; at < len;) {
            ssize_t n = writes ? write((int)fd, data + at, len - at) : read((int)fd, data + at, len - at);
            if (n < 0 && errno == EINTR) continue;
            if (n < 0) return WASI_IO;
            at += (u32)n;
            total += (u32)n;
            if (!writes) return put(w, done, &total, 4);
        }
    }
    return put(w, done, &total, 4);
}

u32 w2c_wasi__snapshot__preview1_fd_write(Wasi *w, u32 fd, u32 pieces, u32 count, u32 done) {
    return transfer(w, fd, pieces, count, done, 1);
}

u32 w2c_wasi__snapshot__preview1_fd_read(Wasi *w, u32 fd, u32 pieces, u32 count, u32 done) {
    return transfer(w, fd, pieces, count, done, 0);
}

u32 w2c_wasi__snapshot__preview1_fd_close(Wasi *w, u32 fd) { return fd > 2 ? WASI_BADF : WASI_SUCCESS; }

u32 w2c_wasi__snapshot__preview1_fd_seek(Wasi *w, u32 fd, u64 by, u32 from, u32 at) { return fd > 2 ? WASI_BADF : WASI_SPIPE; }

/* Of a stream: no flags, and every right. */
u32 w2c_wasi__snapshot__preview1_fd_fdstat_get(Wasi *w, u32 fd, u32 at) {
    if (fd > 2) return WASI_BADF;
    u8 stat[24] = {2};
    memset(stat + 8, 0xff, 16);
    return put(w, at, stat, sizeof stat);
}

/* No directory is open, which ends the search for them. */
u32 w2c_wasi__snapshot__preview1_fd_prestat_get(Wasi *w, u32 fd, u32 at) { return WASI_BADF; }
u32 w2c_wasi__snapshot__preview1_fd_prestat_dir_name(Wasi *w, u32 fd, u32 at, u32 len) { return WASI_BADF; }

u32 w2c_wasi__snapshot__preview1_clock_time_get(Wasi *w, u32 clock, u64 precision, u32 at) {
    struct timespec now;
    if (clock > 1 || clock_gettime(clock == 0 ? CLOCK_REALTIME : CLOCK_MONOTONIC, &now)) return WASI_INVAL;
    u64 ns = (u64)now.tv_sec * 1000000000u + (u64)now.tv_nsec;
    return put(w, at, &ns, 8);
}

static u64 load_long(const u8 *at) {
    u64 n;
    memcpy(&n, at, 8);
    return n;
}

/* Waits for the clock, which is what a program without files can wait for: as long as the shortest of the times. */
u32 w2c_wasi__snapshot__preview1_poll_oneoff(Wasi *w, u32 questions, u32 answers, u32 count, u32 done) {
    u8 *asked = bytes(w, questions, (u64)count * 48);
    if (!asked || !bytes(w, answers, (u64)count * 32)) return WASI_FAULT;
    if (!count) return WASI_INVAL;
    u64 first = UINT64_MAX;
    for (int answering = 0; answering < 2; answering++) {
        u32 events = 0;
        for (u32 i = 0; i < count; i++) {
            const u8 *one = asked + 48 * i;
            u32 clock = load(one + 16);
            if (one[8] != 0) return WASI_BADF;
            if (clock > 1) return WASI_INVAL;
            struct timespec now;
            clock_gettime(clock == 0 ? CLOCK_REALTIME : CLOCK_MONOTONIC, &now);
            u64 ns = (u64)now.tv_sec * 1000000000u + (u64)now.tv_nsec, left = load_long(one + 24);
            if (one[40] & 1) left = left > ns ? left - ns : 0;
            if (!answering) {
                if (left < first) first = left;
            } else if ((one[40] & 1) ? left == 0 : left <= first) {
                u8 event[32] = {0};
                memcpy(event, one, 8);
                put(w, answers + 32 * events++, event, 32);
            }
        }
        if (answering) return put(w, done, &events, 4);
        struct timespec time = {(time_t)(first / 1000000000u), (long)(first % 1000000000u)};
        while (nanosleep(&time, &time) && errno == EINTR) {}
    }
    return WASI_INVAL;
}

u32 w2c_wasi__snapshot__preview1_random_get(Wasi *w, u32 at, u32 len) {
    u8 *to = bytes(w, at, len);
    if (!to) return WASI_FAULT;
    for (u32 done = 0; done < len;) {
        ssize_t n = getrandom(to + done, len - done, 0);
        if (n < 0 && errno != EINTR) return WASI_IO;
        if (n > 0) done += (u32)n;
    }
    return WASI_SUCCESS;
}

/* The two calls that give `count` texts away: how much room they need, then the texts. */
static u32 sizes(Wasi *w, int count, char **texts, u32 count_at, u32 size_at) {
    u32 n = (u32)count, size = 0;
    for (int i = 0; i < count; i++) size += (u32)strlen(texts[i]) + 1;
    u32 failed = put(w, count_at, &n, 4);
    return failed ? failed : put(w, size_at, &size, 4);
}

static u32 fill(Wasi *w, int count, char **texts, u32 list_at, u32 text_at) {
    for (int i = 0; i < count; i++) {
        u32 len = (u32)strlen(texts[i]) + 1;
        u32 failed = put(w, list_at + 4 * (u32)i, &text_at, 4);
        if (!failed) failed = put(w, text_at, texts[i], len);
        if (failed) return failed;
        text_at += len;
    }
    return WASI_SUCCESS;
}

u32 w2c_wasi__snapshot__preview1_args_sizes_get(Wasi *w, u32 count, u32 size) { return sizes(w, w->argc, w->argv, count, size); }
u32 w2c_wasi__snapshot__preview1_args_get(Wasi *w, u32 list, u32 text) { return fill(w, w->argc, w->argv, list, text); }
u32 w2c_wasi__snapshot__preview1_environ_sizes_get(Wasi *w, u32 count, u32 size) { return sizes(w, 0, NULL, count, size); }
u32 w2c_wasi__snapshot__preview1_environ_get(Wasi *w, u32 list, u32 text) { return WASI_SUCCESS; }
u32 w2c_wasi__snapshot__preview1_sched_yield(Wasi *w) { return WASI_SUCCESS; }

void w2c_wasi__snapshot__preview1_proc_exit(Wasi *w, u32 status) { exit((int)status); }

int main(int argc, char **argv) {
    w2c_prog prog;
    Wasi wasi = {&prog, argc, argv};
    wasm_rt_init();
    wasm2c_prog_instantiate(&prog, &wasi);
    WASM_RT_SAVE_STACK_DEPTH();
    wasm_rt_trap_t trap = WASM_RT_SETJMP(g_wasm_rt_jmp_buf);
    if (trap) {
        fprintf(stderr, "wasm trap: %s\n", wasm_rt_strerror(trap));
        return 134;
    }
    w2c_prog_0x5Fstart(&prog);
    wasm2c_prog_free(&prog);
    wasm_rt_free();
    return 0;
}
