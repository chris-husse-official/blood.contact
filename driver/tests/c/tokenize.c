#include "check.h"
#include <stdbool.h>

typedef struct CoreBPE CoreBPE;
#define T(name) __blood_tokenize__##name
Reply T(cl100k)(uint64_t *out, CoreBPE *slot);
Reply T(oracle_encode)(uint64_t *out, const char *text, uint64_t len);
Reply T(CoreBPE__encode_ordinary)(uint64_t *out, const CoreBPE *self, const char *text, uint64_t len);
Reply T(CoreBPE__decode_bytes)(uint64_t *out, const CoreBPE *self, const uint32_t *tokens, uint64_t len);
Reply T(CoreBPE__decode)(uint64_t *out, const CoreBPE *self, const uint32_t *tokens, uint64_t len);
Reply T(CoreBPE__drop)(CoreBPE *self);

/* Copies the elements that `parts` names to `dst` and frees them, as their owner may. */
static bool take(const uint64_t *parts, void *dst, size_t size) {
    void *from = (void *)(uintptr_t)parts[0];
    if (parts[1]) memcpy(dst, from, parts[1] * size);
    if (parts[2]) free(from);
    return true;
}

int main(void) {
    static uint64_t storage[512]; /* the test compares its size with the view */
    CoreBPE *bpe = (CoreBPE *)storage;
    const char text[] = "Hello, w\xc3\xb6rld \xf0\x9f\xa6\x80 a\0b";
    const uint64_t len = sizeof text - 1;
    uint64_t out[4];
    uint32_t tokens[64], want[64];
    char back[64];

    CHECK(GOT(T(cl100k)(out, bpe)) == 0);
    CHECK(GOT(T(CoreBPE__encode_ordinary)(out, bpe, text, len)) == 0);
    uint64_t n = out[1];
    CHECK(n > 4 && n < 64 && take(out, tokens, sizeof *tokens) && tokens[0] == 9906); /* "Hello" */
    CHECK(GOT(T(oracle_encode)(out, text, len)) == 0 && out[1] == n && take(out, want, sizeof *want));
    CHECK(memcmp(tokens, want, n * sizeof *tokens) == 0);
    CHECK(GOT(T(CoreBPE__encode_ordinary)(out, bpe, NULL, 0)) == 0 && out[1] == 0 && take(out, NULL, sizeof *want));

    CHECK(GOT(T(CoreBPE__decode_bytes)(out, bpe, tokens, n)) == 0 && out[1] == len);
    CHECK(take(out, back, 1) && memcmp(back, text, len) == 0);
    CHECK(GOT(T(CoreBPE__decode)(out, bpe, tokens, n)) == 0 && out[1] == len);
    CHECK(take(out, back, 1) && memcmp(back, text, len) == 0);

    /* No such token: DecodeKeyError { token }, and the same as the text of an `anyhow::Error`. */
    const uint32_t unknown = 4000000000u;
    const char message[] = "Invalid token for decoding: 4000000000";
    CHECK(GOT(T(CoreBPE__decode_bytes)(out, bpe, &unknown, 1)) == 1 && out[0] == unknown);
    CHECK(GOT(T(CoreBPE__decode)(out, bpe, &unknown, 1)) == 1 && out[1] == sizeof message - 1);
    CHECK(take(out, back, 1) && memcmp(back, message, sizeof message - 1) == 0);
    CHECK(T(CoreBPE__drop)(bpe).status == 0);
    return 0;
}
