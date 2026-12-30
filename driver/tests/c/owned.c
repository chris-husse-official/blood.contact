/* Linked with `--wrap` for malloc, calloc, realloc and free: `live` counts what Rust and this file hold. */
#include "check.h"
#include <stdbool.h>

typedef struct Token Token;
#define S(name) __blood_shapes__##name
uint8_t S(echo)(uint64_t *out, const char *text, uint64_t len);
uint8_t S(count)(uint64_t *out, uint32_t len, uint32_t room);
uint8_t S(places)(uint64_t *out, const char *text, uint64_t len, uint8_t sought);
uint8_t S(negated)(uint64_t *out, const int64_t *xs, uint64_t len);
uint8_t S(positive)(uint64_t *out, const double *xs, uint64_t len);
uint8_t S(report)(uint64_t *out, const char *text, uint64_t len);
uint8_t S(token_or_fault)(uint64_t *out, Token *slot, const char *fault, uint64_t len);
uint8_t S(only_debug)(uint64_t *out, uint8_t code);
uint8_t S(text_error)(uint64_t *out, const char *text, uint64_t len);
uint8_t S(borrowed_error)(uint64_t *out, const char *text, uint64_t len);
uint8_t S(static_error)(uint64_t *out);
uint8_t S(boxed_error)(uint64_t *out, const char *text, uint64_t len);
uint8_t S(Token__drop)(Token *self);
uint8_t S(0take_u8)(const uint64_t *parts, char *dst);
uint8_t S(0take_u32)(const uint64_t *parts, uint32_t *dst);
uint8_t S(0take_u64)(const uint64_t *parts, uint64_t *dst);
uint8_t S(0take_usize)(const uint64_t *parts, uint64_t *dst);
uint8_t S(0take_isize)(const uint64_t *parts, int64_t *dst);
uint8_t S(0take_bool)(const uint64_t *parts, bool *dst);

static void *held[1024];
static int live;

static void *hold(void *p) {
    CHECK(p != NULL && live < 1024);
    return held[live++] = p;
}
static void release(void *p) {
    int i = 0;
    while (i < live && held[i] != p) i++;
    CHECK(i < live); /* freed twice, or never allocated */
    held[i] = held[--live];
}
void *__real_malloc(size_t size);
void *__real_calloc(size_t n, size_t size);
void *__real_realloc(void *p, size_t size);
void __real_free(void *p);
void *__wrap_malloc(size_t size) { return hold(__real_malloc(size)); }
void *__wrap_calloc(size_t n, size_t size) { return hold(__real_calloc(n, size)); }
void *__wrap_realloc(void *p, size_t size) {
    if (p) release(p);
    return hold(__real_realloc(p, size));
}
void __wrap_free(void *p) {
    if (!p) return;
    release(p);
    __real_free(p);
}

/* Takes the text at `parts` and compares it. The byte after it has to stay as it was. */
static bool is_text(const uint64_t *parts, const char *want, uint64_t len) {
    char text[64];
    memset(text, 0x55, sizeof text);
    CHECK(parts[1] == len && parts[2] >= len);
    CHECK(S(0take_u8)(parts, text) == 0);
    return memcmp(text, want, len) == 0 && text[len] == 0x55;
}
#define TEXT(s) s, sizeof(s) - 1

int main(void) {
    uint64_t out[16], untouched[16], storage[8], empty_storage[8];
    Token *token = (Token *)storage;
    memset(untouched, 0xAB, sizeof untouched);
    memset(empty_storage, 0xCD, sizeof empty_storage);

    /* The first panic allocates things that Rust keeps. */
    CHECK(S(token_or_fault)(out, token, TEXT("panics")) == 2);
    int before = live;

    /* Text: empty, several bytes per character, a NUL inside. */
    CHECK(S(echo)(out, NULL, 0) == 0 && live == before && is_text(out, "", 0));
    CHECK(S(echo)(out, TEXT("h\xc3\xa9llo \xe2\x86\x92 \xf0\x9f\xa6\x80")) == 0 && live == before + 1);
    CHECK(is_text(out, TEXT("h\xc3\xa9llo \xe2\x86\x92 \xf0\x9f\xa6\x80")) && live == before);
    CHECK(S(echo)(out, TEXT("a\0b\0")) == 0 && is_text(out, TEXT("a\0b\0")));

    /* Lists. An empty one with a buffer has something to free, and `dst` may then be anything. */
    uint32_t xs[4] = {9, 9, 9, 9};
    CHECK(S(count)(out, 3, 5) == 0 && out[1] == 3 && out[2] == 8);
    CHECK(S(0take_u32)(out, xs) == 0 && xs[0] == 0 && xs[1] == 1 && xs[2] == 2 && xs[3] == 9);
    CHECK(S(count)(out, 0, 0) == 0 && out[1] == 0 && out[2] == 0 && live == before);
    CHECK(S(0take_u32)(out, NULL) == 0);
    CHECK(S(count)(out, 0, 5) == 0 && out[1] == 0 && out[2] == 5 && live == before + 1);
    CHECK(S(0take_u32)(out, (uint32_t *)1) == 0 && live == before);

    /* `usize` and `isize` have 64 bits in Blood. */
    uint64_t places[3] = {9, 9, 9};
    CHECK(S(places)(out, TEXT("abca"), 'a') == 0 && out[1] == 2);
    CHECK(S(0take_usize)(out, places) == 0 && places[0] == 0 && places[1] == 3 && places[2] == 9);
    int64_t signeds[2] = {INT64_MAX, -5};
    CHECK(S(negated)(out, signeds, 2) == 0 && S(0take_isize)(out, signeds) == 0 && live == before);
    CHECK(signeds[0] == -INT64_MAX && signeds[1] == 5);

    /* Option<Vec<bool>> */
    double ys[2] = {-1.0, 2.0};
    bool signs[2];
    CHECK(S(positive)(out, ys, 0) == 0 && out[0] == 0 && live == before);
    CHECK(S(positive)(out, ys, 2) == 0 && out[0] == 1);
    CHECK(S(0take_bool)(out + 1, signs) == 0 && !signs[0] && signs[1] && live == before);

    /* Report { text: 3 words, note: Option<String>: 4 words, sizes: 3 words, words } */
    uint64_t sizes[2];
    CHECK(S(report)(out, TEXT("one two")) == 0 && live == before + 3 && out[10] == 2);
    CHECK(is_text(out, TEXT("ONE TWO")) && out[3] == 1 && is_text(out + 4, TEXT("two")));
    CHECK(S(0take_u64)(out + 7, sizes) == 0 && sizes[0] == 3 && sizes[1] == 3 && live == before);
    /* A smaller variant leaves the later fields where they were. */
    CHECK(S(report)(out, TEXT("one")) == 0 && live == before + 2 && out[3] == 0 && out[10] == 1);
    CHECK(is_text(out, TEXT("ONE")) && S(0take_u64)(out + 7, sizes) == 0 && live == before);
    /* The error: Empty, or Word { at, text } */
    CHECK(S(report)(out, NULL, 0) == 1 && out[0] == 0 && live == before);
    CHECK(S(report)(out, TEXT("so bad")) == 1 && out[0] == 1 && out[1] == 1 && live == before + 1);
    CHECK(is_text(out + 2, TEXT("bad")) && live == before);

    /* Errors as text. The error itself is gone when the wrapper returns. */
    CHECK(S(token_or_fault)(out, token, TEXT("h\xc3\xa9")) == 1 && live == before + 1);
    CHECK(is_text(out, TEXT("fault: h\xc3\xa9")) && live == before);
    CHECK(S(only_debug)(out, 7) == 1 && is_text(out, TEXT("Unprintable { code: 7 }")));
    CHECK(S(text_error)(out, TEXT("a\0b")) == 1 && is_text(out, TEXT("a\0b")));
    CHECK(S(text_error)(out, NULL, 0) == 1 && is_text(out, "", 0));
    CHECK(S(borrowed_error)(out, TEXT("mine")) == 1 && is_text(out, TEXT("mine")));
    CHECK(S(static_error)(out) == 1 && is_text(out, TEXT("static")));
    CHECK(S(boxed_error)(out, TEXT("x")) == 1 && is_text(out, TEXT("invalid digit found in string")));
    CHECK(S(boxed_error)(out, TEXT("12")) == 0 && out[0] == 12 && live == before);

    /* A panic while an error is printed, or dropped when its text exists already: no text, no object, no leak. */
    const char *faults[3] = {"panics", "fails", "panics when dropped"};
    for (int i = 0; i < 3; i++) {
        memcpy(out, untouched, sizeof out);
        memcpy(storage, empty_storage, sizeof storage);
        CHECK(S(token_or_fault)(out, token, faults[i], strlen(faults[i])) == 2 && live == before);
        CHECK(memcmp(out, untouched, sizeof out) == 0 && memcmp(storage, empty_storage, sizeof storage) == 0);
    }
    /* The object of the same function still arrives, and is dropped once. */
    CHECK(S(token_or_fault)(out, token, NULL, 0) == 0 && out[0] == 1 && live == before + 1);
    CHECK(S(Token__drop)(token) == 0 && live == before);
    return 0;
}
