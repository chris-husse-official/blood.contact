/* What Blood never writes: the wrappers read streams that are wrong. Each is a panic, and nothing is read outside of
 * the buffers. */
#include "check.h"

#define N(name) __blood_nested__##name
Reply N(mixed)(uint64_t *out, uint8_t n, const char *name, uint64_t name_len, const uint64_t *words, uint64_t len,
                 const char *texts, uint64_t texts_len);
Reply N(check)(uint64_t *out, const uint64_t *words, uint64_t len, const char *texts, uint64_t texts_len);
Reply N(is_made)(uint64_t n, const uint64_t *words, uint64_t len, const char *texts, uint64_t texts_len);
Reply N(points)(uint64_t *out, uint64_t n);
Reply N(deep)(uint64_t *out, uint64_t n);
Reply N(depth)(const uint64_t *words, uint64_t len, const char *texts, uint64_t texts_len);
Reply N(sum)(const uint64_t *words, uint64_t len, const char *texts, uint64_t texts_len);
Reply N(marked)(const uint64_t *words, uint64_t len, const char *texts, uint64_t texts_len);
Reply N(0release)(const uint64_t *parts);

int main(void) {
    uint64_t out[6];
    /* ["é", "ab"], and what Rust says about it. */
    const uint64_t good[] = {2, 2, 2};
    CHECK(GOT(N(check)(out, good, 3, "\xc3\xa9" "ab", 4)) == 0);
    CHECK(out[1] == 5 && out[3] == 4 && out[4] == 0 && out[5] == 0);
    CHECK(memcmp((char *)(uintptr_t)out[2], "ab\xc3\xa9", 4) == 0);

    /* An end that comes too early, a list that is longer than all memory, a text that is, and half a character. */
    CHECK(GOT(N(check)(out, good, 2, "\xc3\xa9" "ab", 4)) == 2);
    CHECK(GOT(N(check)(out, good, 0, "", 0)) == 2);
    const uint64_t many[] = {UINT64_MAX, 0, 0};
    CHECK(GOT(N(check)(out, many, 3, "", 0)) == 2);
    const uint64_t large[] = {1, UINT64_MAX};
    CHECK(GOT(N(check)(out, large, 2, "ab", 2)) == 2);
    const uint64_t half[] = {1, 1};
    CHECK(GOT(N(check)(out, half, 2, "\xc3\xa9", 2)) == 2);
    /* A variant that is not there. */
    const uint64_t variant[] = {0, 77, 0};
    CHECK(GOT(N(mixed)(out, 1, "", 0, variant, 3, "", 0)) == 2);

    /* A list as one block. What is left of the last word says nothing. */
    const uint64_t bytes[] = {1, 9, 0x0101010101010101, 0xffffffffffffff02};
    Reply sum = N(sum)(bytes, 4, "", 0);
    CHECK(sum.status == 0 && sum.word == 10);
    CHECK(N(sum)(bytes, 3, "", 0).status == 2);
    const uint64_t all_memory[] = {1, UINT64_MAX, 0, 0};
    CHECK(N(sum)(all_memory, 4, "", 0).status == 2);
    /* 2^61 elements of 32 bytes: the size alone would be 0. */
    const uint64_t overflow[] = {1, UINT64_C(1) << 59, 0, 0};
    CHECK(N(marked)(overflow, 4, "", 0).status == 2);
    struct { uint64_t lists, len; struct { uint32_t id; uint8_t on; double x, y; uint8_t tag; } all[2]; } marked =
        {1, 2, {{5, 1, 2.0, 0.0, 3}, {100, 0, 0.0, 0.0, 0}}};
    Reply m = N(marked)((uint64_t *)&marked, sizeof marked / 8, "", 0);
    CHECK(m.status == 0 && m.word == 10);
    /* No `bool`. */
    marked.all[1].on = 2;
    CHECK(N(marked)((uint64_t *)&marked, sizeof marked / 8, "", 0).status == 2);

    /* What is larger than what the thread keeps belongs to the caller. */
    CHECK(GOT(N(points)(out, 3)) == 0 && out[1] == 10 && out[4] == 0);
    CHECK(((double *)(uintptr_t)out[0])[4] == 1.0);
    CHECK(GOT(N(points)(out, 100000)) == 0 && out[1] == 300001 && out[4] >= out[1]);
    CHECK(N(0release)(out).status == 0);

    /* A deep value and its way back, and one that the stack has no room for, in each direction. */
    CHECK(GOT(N(deep)(out, 1000)) == 0 && out[1] == 1001);
    static uint64_t words[1000001];
    memcpy(words, (void *)(uintptr_t)out[0], 1001 * sizeof words[0]);
    Reply depth = N(depth)(words, 1001, "", 0);
    CHECK(depth.status == 0 && depth.word == 1000);
    CHECK(GOT(N(deep)(out, 1000000)) == 2);
    for (int i = 0; i < 1000000; i++) words[i] = words[0];
    CHECK(N(depth)(words, 1000001, "", 0).status == 2);
    return 0;
}
