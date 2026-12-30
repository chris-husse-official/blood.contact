#include "check.h"

typedef struct Rope Rope;
#define R(name) __blood_rope__Rope__##name
uint8_t R(from_str)(uint64_t *out, Rope *slot, const char *text, uint64_t len);
uint8_t R(insert)(uint64_t *out, Rope *self, uint64_t at, const char *text, uint64_t len);
uint8_t R(len_chars)(uint64_t *out, const Rope *self);
uint8_t R(drop)(Rope *self);

int main(void) {
    uint64_t out[4];
    Rope *r = malloc(64);
    CHECK(R(from_str)(out, r, "h\xc3\xa9llo", 6) == 0);
    CHECK(R(len_chars)(out, r) == 0 && out[0] == 5);
    CHECK(R(insert)(out, r, 5, " world", 6) == 0);
    CHECK(R(len_chars)(out, r) == 0 && out[0] == 11);
    /* `ropey` panics when the place is past the end. */
    CHECK(R(insert)(out, r, 12, "x", 1) == 2);
    CHECK(R(drop)(r) == 0);
    free(r);
    return 0;
}
