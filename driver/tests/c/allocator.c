/* A crate whose own allocator puts something in front of every block, so `free` can only take a copy of one. */
#include "check.h"

#define A(name) __blood_own__##name
Reply A(count)(uint64_t *out, uint32_t len);
Reply A(places)(uint64_t *out, uint32_t len);
Reply A(live)(void);

int main(void) {
    uint64_t out[4];
    for (uint32_t n = 0; n < 3; n++) {
        CHECK(GOT(A(count)(out, n)) == 0 && out[1] == n && out[2] >= n);
        for (uint32_t i = 0; i < n; i++) CHECK(((uint32_t *)(uintptr_t)out[0])[i] == i);
        if (out[2]) free((void *)(uintptr_t)out[0]);
        CHECK(GOT(A(places)(out, n)) == 0 && out[1] == n);
        for (uint32_t i = 0; i < n; i++) CHECK(((uint64_t *)(uintptr_t)out[0])[i] == i);
        if (out[2]) free((void *)(uintptr_t)out[0]);
    }
    CHECK(GOT(A(live)()) == 0 && out[0] == 0);
    return 0;
}
