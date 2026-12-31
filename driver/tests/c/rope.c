#include "check.h"

typedef struct Rope Rope;
typedef struct Slice Slice;
typedef struct Bytes Bytes;
#define R(name) __blood_rope__##name
Reply R(Rope__from_str)(Rope *slot, const char *text, uint64_t len);
Reply R(Rope__insert)(Rope *self, uint64_t at, const char *text, uint64_t len);
Reply R(Rope__len_chars)(const Rope *self);
Reply R(Rope__bytes)(Bytes *slot, const Rope *self);
Reply R(Rope__drop)(Rope *self);
Reply R(RopeSlice__get_line)(Slice *slot, const Slice *self, uint64_t line);
Reply R(RopeSlice__as_str)(uint64_t *out, const Slice *self);
Reply R(slice)(uint64_t *out, Slice *slot, const Rope *rope, uint64_t start, uint64_t end);
Reply R(next_byte)(uint64_t *out, Bytes *bytes);
Reply R(Bytes__drop)(Bytes *self);

int main(void) {
    uint64_t out[4];
    unsigned char untouched[256];
    Rope *r = malloc(64);
    Slice *s = malloc(256), *line = malloc(256);
    Bytes *bytes = malloc(1024);
    CHECK(GOT(R(Rope__from_str)(r, "h\xc3\xa9llo", 6)) == 0);
    CHECK(GOT(R(Rope__len_chars)(r)) == 0 && out[0] == 5);
    CHECK(GOT(R(Rope__insert)(r, 5, "\nworld", 6)) == 0);
    CHECK(GOT(R(Rope__len_chars)(r)) == 0 && out[0] == 11);
    /* `ropey` panics when the place is past the end. */
    CHECK(GOT(R(Rope__insert)(r, 12, "x", 1)) == 2);

    /* A range that is not there: status 1, the error's words, and the slot untouched. */
    memset(s, 0xAB, 256);
    memset(untouched, 0xAB, 256);
    CHECK(GOT(R(slice)(out, s, r, 3, 12)) == 1 && out[0] == 3 && out[1] == 12 && out[2] == 11);
    CHECK(memcmp(s, untouched, 256) == 0);

    /* A part of a part points into the rope, so it needs neither the first slice nor its storage. */
    CHECK(GOT(R(slice)(out, s, r, 1, 8)) == 0);
    CHECK(GOT(R(RopeSlice__get_line)(line, s, 1)) == 0 && out[0] == 1);
    CHECK(GOT(R(RopeSlice__get_line)(line, s, 2)) == 0 && out[0] == 0);
    memset(s, 0xAB, 256);
    CHECK(GOT(R(RopeSlice__as_str)(out, line)) == 0 && out[0] == 1 && out[2] == 2);
    CHECK(memcmp((char *)(uintptr_t)out[1], "wo", 2) == 0);

    /* A borrowed value that is not `Copy` has a drop of its own. */
    CHECK(GOT(R(Rope__bytes)(bytes, r)) == 0);
    CHECK(GOT(R(next_byte)(out, bytes)) == 0 && out[0] == 1 && out[1] == 'h');
    CHECK(GOT(R(next_byte)(out, bytes)) == 0 && out[0] == 1 && out[1] == 0xc3);
    CHECK(R(Bytes__drop)(bytes).status == 0);
    CHECK(R(Rope__drop)(r).status == 0);
    free(r); free(s); free(line); free(bytes);
    return 0;
}
