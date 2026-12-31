#include "check.h"

typedef struct Rope Rope;
typedef struct Slice Slice;
typedef struct Bytes Bytes;
#define R(name) __blood_rope__##name
uint8_t R(Rope__from_str)(uint64_t *out, Rope *slot, const char *text, uint64_t len);
uint8_t R(Rope__insert)(uint64_t *out, Rope *self, uint64_t at, const char *text, uint64_t len);
uint8_t R(Rope__len_chars)(uint64_t *out, const Rope *self);
uint8_t R(Rope__bytes)(uint64_t *out, Bytes *slot, const Rope *self);
uint8_t R(Rope__drop)(Rope *self);
uint8_t R(RopeSlice__get_line)(uint64_t *out, Slice *slot, const Slice *self, uint64_t line);
uint8_t R(RopeSlice__as_str)(uint64_t *out, const Slice *self);
uint8_t R(slice)(uint64_t *out, Slice *slot, const Rope *rope, uint64_t start, uint64_t end);
uint8_t R(next_byte)(uint64_t *out, Bytes *bytes);
uint8_t R(Bytes__drop)(Bytes *self);

int main(void) {
    uint64_t out[4];
    unsigned char untouched[256];
    Rope *r = malloc(64);
    Slice *s = malloc(256), *line = malloc(256);
    Bytes *bytes = malloc(1024);
    CHECK(R(Rope__from_str)(out, r, "h\xc3\xa9llo", 6) == 0);
    CHECK(R(Rope__len_chars)(out, r) == 0 && out[0] == 5);
    CHECK(R(Rope__insert)(out, r, 5, "\nworld", 6) == 0);
    CHECK(R(Rope__len_chars)(out, r) == 0 && out[0] == 11);
    /* `ropey` panics when the place is past the end. */
    CHECK(R(Rope__insert)(out, r, 12, "x", 1) == 2);

    /* A range that is not there: status 1, the error's words, and the slot untouched. */
    memset(s, 0xAB, 256);
    memset(untouched, 0xAB, 256);
    CHECK(R(slice)(out, s, r, 3, 12) == 1 && out[0] == 3 && out[1] == 12 && out[2] == 11);
    CHECK(memcmp(s, untouched, 256) == 0);

    /* A part of a part points into the rope, so it needs neither the first slice nor its storage. */
    CHECK(R(slice)(out, s, r, 1, 8) == 0);
    CHECK(R(RopeSlice__get_line)(out, line, s, 1) == 0 && out[0] == 1);
    CHECK(R(RopeSlice__get_line)(out, line, s, 2) == 0 && out[0] == 0);
    memset(s, 0xAB, 256);
    CHECK(R(RopeSlice__as_str)(out, line) == 0 && out[0] == 1 && out[2] == 2);
    CHECK(memcmp((char *)(uintptr_t)out[1], "wo", 2) == 0);

    /* A borrowed value that is not `Copy` has a drop of its own. */
    CHECK(R(Rope__bytes)(out, bytes, r) == 0);
    CHECK(R(next_byte)(out, bytes) == 0 && out[0] == 1 && out[1] == 'h');
    CHECK(R(next_byte)(out, bytes) == 0 && out[0] == 1 && out[1] == 0xc3);
    CHECK(R(Bytes__drop)(bytes) == 0);
    CHECK(R(Rope__drop)(r) == 0);
    free(r); free(s); free(line); free(bytes);
    return 0;
}
