/* Started operations: each way to end, with an object that they borrow. */
#include "check.h"
#include <threads.h>

#define D(name) __blood_demo__##name
typedef struct Gate Gate;
Reply D(Gate__new)(Gate *slot);
Reply D(Gate__open)(const Gate *);
Reply D(Gate__inside)(const Gate *);
Reply D(Gate__polls)(const Gate *);
Reply D(Gate__drop)(Gate *);
Reply D(Gate__echo)(uint64_t *out, const Gate *, const char *, uint64_t);
Reply D(0start_Gate__echo)(const Gate *, const char *, uint64_t);
Reply D(0wait_Gate__echo)(uint64_t *out, uint64_t operation);
Reply D(0start_Gate__sum)(const Gate *, const uint64_t *, uint64_t);
Reply D(0wait_Gate__sum)(uint64_t operation);
Reply D(0start_Gate__copy)(const Gate *);
Reply D(0wait_Gate__copy)(Gate *slot, uint64_t operation);
Reply D(0start_Gate__fail)(const Gate *);
Reply D(0wait_Gate__fail)(uint64_t operation);
Reply D(0start_Gate__fail_late)(const Gate *);
Reply D(0wait_Gate__fail_late)(uint64_t operation);
Reply D(0wait_for)(uint64_t operation, uint64_t nanoseconds);
Reply D(0cancel)(uint64_t operation);
Reply D(lose)(_Bool);

static Gate *gate(void) {
    Gate *g = malloc(4096);
    CHECK(D(Gate__new)(g).status == 0);
    return g;
}

/* Nothing holds the gate any more, so it can go. */
static void end(Gate *g) {
    CHECK(D(Gate__inside)(g).word == 0);
    CHECK(D(Gate__drop)(g).status == 0);
    memset(g, 0xee, 4096);
    free(g);
}

static uint64_t started(Reply r) {
    CHECK(r.status == 0 && r.word != 0);
    return r.word;
}

static void until_polled(const Gate *g, uint64_t times) {
    while (D(Gate__polls)(g).word < times) thrd_sleep(&(struct timespec){.tv_nsec = 100000}, NULL);
}

int main(void) {
    uint64_t out[3];
    const uint64_t second = 1000000000;

    /* It waits, then it is done. The text was copied, so the caller's may change. */
    Gate *g = gate();
    char text[] = "ab";
    uint64_t op = started(D(0start_Gate__echo)(g, text, 2));
    memset(text, 'x', 2);
    until_polled(g, 1);
    CHECK(D(0wait_for)(op, 0).word == 0 && D(0wait_for)(op, 1000000).word == 0);
    CHECK(D(Gate__open)(g).status == 0);
    CHECK(D(0wait_for)(op, UINT64_MAX).word == 1 && D(0wait_for)(op, 0).word == 1);
    CHECK(GOT(D(0wait_Gate__echo)(out, op)) == 0 && out[1] == 4);
    CHECK(memcmp((char *)(uintptr_t)out[0], "abab", 4) == 0);
    free((void *)(uintptr_t)out[0]);

    /* The error, and the call that waits by itself. */
    CHECK(GOT(D(0wait_Gate__echo)(out, started(D(0start_Gate__echo)(g, NULL, 0)))) == 1 && out[1] == 5);
    free((void *)(uintptr_t)out[0]);
    CHECK(GOT(D(Gate__echo)(out, g, "c", 1)) == 0 && out[1] == 2);
    free((void *)(uintptr_t)out[0]);

    /* A slice in, an object out. */
    uint64_t numbers[] = {1, 2, 3};
    CHECK(D(0wait_Gate__sum)(started(D(0start_Gate__sum)(g, numbers, 3))).word == 6);
    Gate *copy = malloc(4096);
    CHECK(D(0wait_Gate__copy)(copy, started(D(0start_Gate__copy)(g))).status == 0);
    end(copy);
    end(g);

    /* Waiting starts before the end. */
    g = gate();
    op = started(D(0start_Gate__sum)(g, numbers, 3));
    CHECK(D(0wait_for)(op, second / 100).word == 0);
    CHECK(D(Gate__open)(g).status == 0);
    CHECK(D(0wait_Gate__sum)(op).word == 6);
    end(g);

    /* Panics, in a poll and in a drop. */
    g = gate();
    CHECK(D(Gate__open)(g).status == 0);
    CHECK(D(0wait_Gate__fail)(started(D(0start_Gate__fail)(g))).status == 2);
    CHECK(D(0wait_Gate__fail_late)(started(D(0start_Gate__fail_late)(g))).status == 2);
    CHECK(D(0cancel)(started(D(0start_Gate__fail)(g))).status == 0);
    end(g);

    /* Ended while it waits, or before the runtime got to it, or when it is done: the gate can go at once. */
    for (int i = 0; i < 300; i++) {
        g = gate();
        if (i % 3 == 2) D(Gate__open)(g);
        op = started(D(0start_Gate__copy)(g));
        if (i % 3 == 1) until_polled(g, 1);
        CHECK(D(0cancel)(op).status == 0);
        end(g);
    }
    g = gate();
    op = started(D(0start_Gate__fail_late)(g));
    until_polled(g, 1);
    CHECK(D(0cancel)(op).status == 2);
    end(g);

    /* The runtime forgets it. */
    g = gate();
    D(lose)(1);
    op = started(D(0start_Gate__sum)(g, numbers, 3));
    CHECK(D(0wait_for)(op, UINT64_MAX).word == 1);
    CHECK(D(0wait_Gate__sum)(op).status == 2);
    CHECK(D(0cancel)(started(D(0start_Gate__sum)(g, numbers, 3))).status == 0);
    end(g);
    puts("done");
    return 0;
}
