#include "check.h"

typedef struct Counter Counter;
typedef struct { uint64_t words[2]; } Moment; /* the view says 16 bytes */
#define E(name) __blood_expose__##name
uint8_t E(Counter__new)(uint64_t *out, Counter *slot, const char *name, uint64_t len);
uint8_t E(Counter__bump)(uint64_t *out, Counter *self);
uint8_t E(Counter__name)(uint64_t *out, const Counter *self);
uint8_t E(Counter__drop)(Counter *self);
uint8_t E(add_all)(uint64_t *out, Counter *counter, const uint64_t *items, uint64_t len);
uint8_t E(Moment__new)(uint64_t *out, Moment *slot, uint64_t seconds, uint32_t ticks);
uint8_t E(Moment__seconds)(uint64_t *out, const Moment *self);
uint8_t E(Moment__ticks)(uint64_t *out, Moment *self);
uint8_t E(Moment__advance)(uint64_t *out, Moment *self, uint64_t seconds);
uint8_t E(later)(uint64_t *out, Moment *slot, Moment *a, const Moment *b);
uint8_t E(between)(uint64_t *out, const Moment *a, const Moment *b);
uint8_t E(Span__len)(uint64_t *out, const uint64_t *self);

int main(void) {
    uint64_t out[4];
    Counter *c = malloc(64);
    CHECK(E(Counter__new)(out, c, "clicks", 6) == 0);
    CHECK(E(Counter__bump)(out, c) == 0 && out[0] == 1);
    uint64_t items[2] = {10, 20};
    CHECK(E(add_all)(out, c, items, 2) == 0);
    CHECK(E(Counter__bump)(out, c) == 0 && out[0] == 32);
    CHECK(E(Counter__name)(out, c) == 0 && out[1] == 6 && memcmp((char *)(uintptr_t)out[0], "clicks", 6) == 0);
    CHECK(E(Counter__drop)(c) == 0);
    free(c);

    /* Inline: written into a slot, passed by address, and a copy of the bytes is a value of its own. */
    Moment a, b, later;
    CHECK(E(Moment__new)(out, &a, 5, 7) == 0);
    b = a;
    CHECK(E(Moment__advance)(out, &b, 10) == 0);
    CHECK(E(Moment__seconds)(out, &a) == 0 && out[0] == 5);
    CHECK(E(Moment__seconds)(out, &b) == 0 && out[0] == 15);
    CHECK(E(Moment__ticks)(out, &b) == 0 && out[0] == 7);
    CHECK(E(between)(out, &a, &b) == 0 && out[0] == 5 && out[1] == 15);
    CHECK(E(Span__len)(out, out) == 0 && out[0] == 10);
    CHECK(E(later)(out, &later, &a, &b) == 0 && out[0] == 1);
    CHECK(E(Moment__seconds)(out, &later) == 0 && out[0] == 15);
    memset(&later, 0xAB, sizeof later);
    CHECK(E(later)(out, &later, &a, &a) == 0 && out[0] == 0);
    CHECK(later.words[0] == 0xABABABABABABABABu && later.words[1] == 0xABABABABABABABABu);
    return 0;
}
