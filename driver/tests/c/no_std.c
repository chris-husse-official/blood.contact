/* A crate without `std`: an object, a text, an error and a panic. */
#include "check.h"

#define B(name) __blood_bare__##name
typedef struct Bag Bag;
Reply B(Bag__new)(uint64_t *out, Bag *slot);
Reply B(Bag__put)(Bag *self, uint32_t n);
Reply B(Bag__text)(uint64_t *out, const Bag *self);
Reply B(Bag__drop)(Bag *self);
Reply B(half)(uint64_t *out, uint32_t n);
Reply B(stops)(uint32_t n);

int main(void) {
    uint64_t out[4];
    Bag *bag = malloc(256);
    CHECK(B(Bag__new)(out, bag).status == 0);
    for (uint32_t n = 1; n < 40; n++) CHECK(GOT(B(Bag__put)(bag, n)) == 0 && out[0] == n);
    CHECK(GOT(B(Bag__text)(out, bag)) == 0 && out[1] == 9 + 2 * 30 && memcmp((char *)(uintptr_t)out[0], "12345", 5) == 0);
    free((void *)(uintptr_t)out[0]);
    CHECK(B(Bag__drop)(bag).status == 0);
    free(bag);
    CHECK(GOT(B(half)(out, 8)) == 0 && out[0] == 4);
    CHECK(GOT(B(half)(out, 7)) == 1);
    CHECK(GOT(B(stops)(1)) == 0 && out[0] == 1 && B(stops)(2).status == 2);
    return 0;
}
