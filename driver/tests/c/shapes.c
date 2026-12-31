#include "check.h"
#include <stdbool.h>

typedef struct Token Token;
#define S(name) __blood_shapes__##name
Reply S(Token__new)(Token *slot, uint32_t id, const char *text, uint64_t len);
Reply S(Token__id)(const Token *self);
Reply S(Token__into_len)(Token *self);
Reply S(Token__renamed)(Token *slot, Token *self, const char *text, uint64_t len, bool panic);
Reply S(Token__rest)(uint64_t *out, const Token *self, const char *prefix, uint64_t len);
Reply S(Token__drop)(Token *self);
Reply S(Mixed__sum)(const uint64_t *self);
Reply S(Mixed__negated)(uint64_t *out, const uint64_t *self);
Reply S(find)(uint64_t *out, Token *slot, uint32_t id, bool fail);
Reply S(double)(int32_t *xs, uint64_t len);
Reply S(tail)(uint64_t *out, const int32_t *xs, uint64_t len);
Reply S(sorted)(uint64_t *out, int32_t *xs, uint64_t len);
Reply S(explode)(void);
Reply S(scalars)(int8_t a, bool b, float c, uint64_t d, uint16_t e);

int main(void) {
    uint64_t out[8];
    unsigned char untouched[64];
    Token *t = malloc(64), *u = malloc(64);

    CHECK(GOT(S(scalars)(-3, true, 0.5f, 1000, 65535)) == 0 && out[0] == f64_bits(66533.5));

    /* Mixed { tiny, flag, type: Kind (tag, 2 words), limit: Option<i64> (tag, 1 word), size } */
    uint64_t pair[8] = {(uint64_t)-5, 1, 1, 3, f32_bits(2.0f), 1, (uint64_t)-100, 40};
    CHECK(GOT(S(Mixed__sum)(pair)) == 0 && (int64_t)out[0] == -5 + 1 + 3 + 2 - 100 + 40);
    CHECK(GOT(S(Mixed__negated)(out, pair)) == 0);
    CHECK(out[0] == 5 && out[1] == 0 && out[2] == 1 && out[3] == 65532 && out[4] == f32_bits(-2.0f));
    CHECK(out[5] == 1 && out[6] == 100 && out[7] == 41);
    /* A smaller variant leaves the later fields where they were. */
    uint64_t empty[8] = {5, 0, 0, 77, 77, 0, 77, 1};
    CHECK(GOT(S(Mixed__negated)(out, empty)) == 0);
    CHECK((int64_t)out[0] == -5 && out[1] == 1 && out[2] == 2 && (int64_t)out[3] == -1 && out[5] == 0 && out[7] == 2);
    /* A variant number that does not exist is refused, not undefined behaviour. */
    empty[2] = 3;
    CHECK(GOT(S(Mixed__sum)(empty)) == 2);

    /* An object by value is read out of its storage, which can be used again at once. */
    CHECK(GOT(S(Token__new)(t, 7, "abcd", 4)) == 0);
    CHECK(GOT(S(Token__renamed)(t, t, "xyz", 3, false)) == 0);
    CHECK(GOT(S(Token__id)(t)) == 0 && out[0] == 7);
    CHECK(GOT(S(Token__rest)(out, t, "x", 1)) == 0 && out[0] == 1 && out[2] == 2 && memcmp((char *)(uintptr_t)out[1], "yz", 2) == 0);
    CHECK(GOT(S(Token__rest)(out, t, "q", 1)) == 0 && out[0] == 0);
    memset(u, 0xAB, 64);
    memset(untouched, 0xAB, 64);
    CHECK(GOT(S(Token__renamed)(u, t, "xyz", 3, true)) == 2 && memcmp(u, untouched, 64) == 0);
    CHECK(GOT(S(Token__new)(t, 1, "abcd", 4)) == 0 && GOT(S(Token__into_len)(t)) == 0 && out[0] == 4);

    /* Result<Option<Token>, Kind>: the slot is written only for Some. */
    CHECK(GOT(S(find)(out, u, 0, false)) == 0 && out[0] == 0 && memcmp(u, untouched, 64) == 0);
    CHECK(GOT(S(find)(out, u, 9, true)) == 1 && out[0] == 1 && out[1] == 7 && out[2] == f32_bits(0.5f));
    CHECK(memcmp(u, untouched, 64) == 0);
    CHECK(GOT(S(find)(out, u, 9, false)) == 0 && out[0] == 1);
    CHECK(GOT(S(Token__id)(u)) == 0 && out[0] == 9 && S(Token__drop)(u).status == 0);

    int32_t xs[3] = {1, -2, 3};
    CHECK(GOT(S(double)(xs, 3)) == 0 && xs[0] == 2 && xs[1] == -4 && xs[2] == 6);
    CHECK(GOT(S(tail)(out, xs, 3)) == 0 && out[0] == (uint64_t)(uintptr_t)&xs[1] && out[1] == 2);
    CHECK(GOT(S(tail)(out, NULL, 0)) == 2);
    CHECK(GOT(S(sorted)(out, xs, 3)) == 0 && xs[0] == -4 && xs[2] == 6 && out[0] == (uint64_t)(uintptr_t)xs && out[1] == 3);
    /* A panic whose payload panics when it is dropped. */
    CHECK(GOT(S(explode)()) == 2);
    free(t); free(u);
    return 0;
}
