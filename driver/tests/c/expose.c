#include "check.h"

typedef struct Counter Counter;
typedef struct { uint64_t words[2]; } Moment; /* the view says 16 bytes */
/* As an argument, a small `Copy` object is its words. */
#define WORDS(m) (m).words[0], (m).words[1]
#define E(name) __blood_expose__##name
Reply E(Counter__new)(Counter *slot, const char *name, uint64_t len);
Reply E(Counter__bump)(Counter *self);
Reply E(Counter__name)(uint64_t *out, const Counter *self);
Reply E(Counter__drop)(Counter *self);
Reply E(add_all)(Counter *counter, const uint64_t *items, uint64_t len);
Reply E(Moment__new)(Moment *slot, uint64_t seconds, uint32_t ticks);
Reply E(Moment__seconds)(uint64_t self_0, uint64_t self_1);
Reply E(Moment__ticks)(uint64_t self_0, uint64_t self_1);
Reply E(Moment__advance)(Moment *self, uint64_t seconds);
Reply E(later)(Moment *slot, uint64_t a_0, uint64_t a_1, uint64_t b_0, uint64_t b_1);
Reply E(between)(uint64_t *out, uint64_t a_0, uint64_t a_1, uint64_t b_0, uint64_t b_1);
Reply E(Span__len)(uint64_t start, uint64_t end);

int main(void) {
    uint64_t out[4];
    Counter *c = malloc(64);
    CHECK(GOT(E(Counter__new)(c, "clicks", 6)) == 0);
    CHECK(GOT(E(Counter__bump)(c)) == 0 && out[0] == 1);
    uint64_t items[2] = {10, 20};
    CHECK(GOT(E(add_all)(c, items, 2)) == 0);
    CHECK(GOT(E(Counter__bump)(c)) == 0 && out[0] == 32);
    CHECK(GOT(E(Counter__name)(out, c)) == 0 && out[1] == 6 && memcmp((char *)(uintptr_t)out[0], "clicks", 6) == 0);
    CHECK(E(Counter__drop)(c).status == 0);
    free(c);

    /* Inline: written into a slot, passed by address, and a copy of the bytes is a value of its own. */
    Moment a, b, later;
    CHECK(GOT(E(Moment__new)(&a, 5, 7)) == 0);
    b = a;
    CHECK(GOT(E(Moment__advance)(&b, 10)) == 0);
    CHECK(GOT(E(Moment__seconds)(WORDS(a))) == 0 && out[0] == 5);
    CHECK(GOT(E(Moment__seconds)(WORDS(b))) == 0 && out[0] == 15);
    CHECK(GOT(E(Moment__ticks)(WORDS(b))) == 0 && out[0] == 7);
    CHECK(GOT(E(between)(out, WORDS(a), WORDS(b))) == 0 && out[0] == 5 && out[1] == 15);
    CHECK(GOT(E(Span__len)(out[0], out[1])) == 0 && out[0] == 10);
    CHECK(GOT(E(later)(&later, WORDS(a), WORDS(b))) == 0 && out[0] == 1);
    CHECK(GOT(E(Moment__seconds)(WORDS(later))) == 0 && out[0] == 15);
    memset(&later, 0xAB, sizeof later);
    CHECK(GOT(E(later)(&later, WORDS(a), WORDS(a))) == 0 && out[0] == 0);
    CHECK(later.words[0] == 0xABABABABABABABABu && later.words[1] == 0xABABABABABABABABu);
    return 0;
}
