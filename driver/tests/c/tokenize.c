#include "check.h"

typedef struct CoreBPE CoreBPE;
#define T(name) __blood_tokenize__##name
uint8_t T(cl100k)(uint64_t *out, CoreBPE *slot);
uint8_t T(oracle_encode)(uint64_t *out, const char *text, uint64_t len);
uint8_t T(CoreBPE__encode_ordinary)(uint64_t *out, const CoreBPE *self, const char *text, uint64_t len);
uint8_t T(CoreBPE__decode_bytes)(uint64_t *out, const CoreBPE *self, const uint32_t *tokens, uint64_t len);
uint8_t T(CoreBPE__decode)(uint64_t *out, const CoreBPE *self, const uint32_t *tokens, uint64_t len);
uint8_t T(CoreBPE__drop)(CoreBPE *self);
uint8_t T(0take_u8)(const uint64_t *parts, char *dst);
uint8_t T(0take_u32)(const uint64_t *parts, uint32_t *dst);

int main(void) {
    static uint64_t storage[512]; /* the test compares its size with the view */
    CoreBPE *bpe = (CoreBPE *)storage;
    const char text[] = "Hello, w\xc3\xb6rld \xf0\x9f\xa6\x80 a\0b";
    const uint64_t len = sizeof text - 1;
    uint64_t out[4];
    uint32_t tokens[64], want[64];
    char back[64];

    CHECK(T(cl100k)(out, bpe) == 0);
    CHECK(T(CoreBPE__encode_ordinary)(out, bpe, text, len) == 0);
    uint64_t n = out[1];
    CHECK(n > 4 && n < 64 && T(0take_u32)(out, tokens) == 0 && tokens[0] == 9906); /* "Hello" */
    CHECK(T(oracle_encode)(out, text, len) == 0 && out[1] == n && T(0take_u32)(out, want) == 0);
    CHECK(memcmp(tokens, want, n * sizeof *tokens) == 0);
    CHECK(T(CoreBPE__encode_ordinary)(out, bpe, NULL, 0) == 0 && out[1] == 0 && T(0take_u32)(out, NULL) == 0);

    CHECK(T(CoreBPE__decode_bytes)(out, bpe, tokens, n) == 0 && out[1] == len);
    CHECK(T(0take_u8)(out, back) == 0 && memcmp(back, text, len) == 0);
    CHECK(T(CoreBPE__decode)(out, bpe, tokens, n) == 0 && out[1] == len);
    CHECK(T(0take_u8)(out, back) == 0 && memcmp(back, text, len) == 0);

    /* No such token: DecodeKeyError { token }, and the same as the text of an `anyhow::Error`. */
    const uint32_t unknown = 4000000000u;
    const char message[] = "Invalid token for decoding: 4000000000";
    CHECK(T(CoreBPE__decode_bytes)(out, bpe, &unknown, 1) == 1 && out[0] == unknown);
    CHECK(T(CoreBPE__decode)(out, bpe, &unknown, 1) == 1 && out[1] == sizeof message - 1);
    CHECK(T(0take_u8)(out, back) == 0 && memcmp(back, message, sizeof message - 1) == 0);
    CHECK(T(CoreBPE__drop)(bpe) == 0);
    return 0;
}
