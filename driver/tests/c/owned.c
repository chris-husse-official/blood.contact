/* Linked with `--wrap` for malloc, calloc, realloc and free: `live` counts what Rust and this file hold. */
#include "check.h"
#include <stdbool.h>

typedef struct Token Token;
#define S(name) __blood_shapes__##name
Reply S(echo)(uint64_t *out, const char *text, uint64_t len);
Reply S(count)(uint64_t *out, uint32_t len, uint32_t room);
Reply S(places)(uint64_t *out, const char *text, uint64_t len, uint8_t sought);
Reply S(negated)(uint64_t *out, const int64_t *xs, uint64_t len);
Reply S(positive)(uint64_t *out, const double *xs, uint64_t len);
Reply S(report)(uint64_t *out, const char *text, uint64_t len);
Reply S(token_or_fault)(uint64_t *out, Token *slot, const char *fault, uint64_t len);
Reply S(only_debug)(uint64_t *out, uint8_t code);
Reply S(text_error)(uint64_t *out, const char *text, uint64_t len);
Reply S(borrowed_error)(uint64_t *out, const char *text, uint64_t len);
Reply S(static_error)(uint64_t *out);
Reply S(boxed_error)(uint64_t *out, const char *text, uint64_t len);
Reply S(Token__drop)(Token *self);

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

/* Copies the elements that `parts` names to `dst`, and frees their buffer: it comes from `malloc`. */
static bool take(const uint64_t *parts, void *dst, size_t size) {
    void *from = (void *)(uintptr_t)parts[0];
    CHECK(parts[1] <= parts[2]);
    if (parts[1]) memcpy(dst, from, parts[1] * size);
    if (parts[2]) free(from);
    return true;
}

/* Takes the text at `parts` and compares it. The byte after it has to stay as it was. */
static bool is_text(const uint64_t *parts, const char *want, uint64_t len) {
    char text[64];
    memset(text, 0x55, sizeof text);
    CHECK(parts[1] == len && parts[2] >= len);
    take(parts, text, 1);
    return memcmp(text, want, len) == 0 && text[len] == 0x55;
}
#define TEXT(s) s, sizeof(s) - 1

int main(void) {
    uint64_t out[16], untouched[16], storage[8], empty_storage[8];
    Token *token = (Token *)storage;
    memset(untouched, 0xAB, sizeof untouched);
    memset(empty_storage, 0xCD, sizeof empty_storage);

    /* The first panic allocates things that Rust keeps. */
    CHECK(GOT(S(token_or_fault)(out, token, TEXT("panics"))) == 2);
    int before = live;

    /* Text: empty, several bytes per character, a NUL inside. */
    CHECK(GOT(S(echo)(out, NULL, 0)) == 0 && live == before && is_text(out, "", 0));
    CHECK(GOT(S(echo)(out, TEXT("h\xc3\xa9llo \xe2\x86\x92 \xf0\x9f\xa6\x80"))) == 0 && live == before + 1);
    CHECK(is_text(out, TEXT("h\xc3\xa9llo \xe2\x86\x92 \xf0\x9f\xa6\x80")) && live == before);
    CHECK(GOT(S(echo)(out, TEXT("a\0b\0"))) == 0 && is_text(out, TEXT("a\0b\0")));

    /* Lists. An empty one can have a buffer. */
    uint32_t xs[4] = {9, 9, 9, 9};
    CHECK(GOT(S(count)(out, 3, 5)) == 0 && out[1] == 3 && out[2] == 8);
    CHECK(take(out, xs, 4) && xs[0] == 0 && xs[1] == 1 && xs[2] == 2 && xs[3] == 9);
    CHECK(GOT(S(count)(out, 0, 0)) == 0 && out[1] == 0 && out[2] == 0 && live == before);
    CHECK(take(out, NULL, 4) && live == before);
    CHECK(GOT(S(count)(out, 0, 5)) == 0 && out[1] == 0 && out[2] == 5 && live == before + 1);
    CHECK(take(out, NULL, 4) && live == before);

    /* `usize` and `isize` have 64 bits in Blood. */
    uint64_t places[3] = {9, 9, 9};
    CHECK(GOT(S(places)(out, TEXT("abca"), 'a')) == 0 && out[1] == 2);
    CHECK(take(out, places, 8) && places[0] == 0 && places[1] == 3 && places[2] == 9);
    int64_t signeds[2] = {INT64_MAX, -5};
    CHECK(GOT(S(negated)(out, signeds, 2)) == 0 && take(out, signeds, 8) && live == before);
    CHECK(signeds[0] == -INT64_MAX && signeds[1] == 5);

    /* Option<Vec<bool>> */
    double ys[2] = {-1.0, 2.0};
    bool signs[2];
    CHECK(GOT(S(positive)(out, ys, 0)) == 0 && out[0] == 0 && live == before);
    CHECK(GOT(S(positive)(out, ys, 2)) == 0 && out[0] == 1);
    CHECK(take(out + 1, signs, 1) && !signs[0] && signs[1] && live == before);

    /* Report { text: 3 words, note: Option<String>: 4 words, sizes: 3 words, words } */
    uint64_t sizes[2];
    CHECK(GOT(S(report)(out, TEXT("one two"))) == 0 && live == before + 3 && out[10] == 2);
    CHECK(is_text(out, TEXT("ONE TWO")) && out[3] == 1 && is_text(out + 4, TEXT("two")));
    CHECK(take(out + 7, sizes, 8) && sizes[0] == 3 && sizes[1] == 3 && live == before);
    /* A smaller variant leaves the later fields where they were. */
    CHECK(GOT(S(report)(out, TEXT("one"))) == 0 && live == before + 2 && out[3] == 0 && out[10] == 1);
    CHECK(is_text(out, TEXT("ONE")) && take(out + 7, sizes, 8) && live == before);
    /* The error: Empty, or Word { at, text } */
    CHECK(GOT(S(report)(out, NULL, 0)) == 1 && out[0] == 0 && live == before);
    CHECK(GOT(S(report)(out, TEXT("so bad"))) == 1 && out[0] == 1 && out[1] == 1 && live == before + 1);
    CHECK(is_text(out + 2, TEXT("bad")) && live == before);

    /* Errors as text. The error itself is gone when the wrapper returns. */
    CHECK(GOT(S(token_or_fault)(out, token, TEXT("h\xc3\xa9"))) == 1 && live == before + 1);
    CHECK(is_text(out, TEXT("fault: h\xc3\xa9")) && live == before);
    CHECK(GOT(S(only_debug)(out, 7)) == 1 && is_text(out, TEXT("Unprintable { code: 7 }")));
    CHECK(GOT(S(text_error)(out, TEXT("a\0b"))) == 1 && is_text(out, TEXT("a\0b")));
    CHECK(GOT(S(text_error)(out, NULL, 0)) == 1 && is_text(out, "", 0));
    CHECK(GOT(S(borrowed_error)(out, TEXT("mine"))) == 1 && is_text(out, TEXT("mine")));
    CHECK(GOT(S(static_error)(out)) == 1 && is_text(out, TEXT("static")));
    CHECK(GOT(S(boxed_error)(out, TEXT("x"))) == 1 && is_text(out, TEXT("invalid digit found in string")));
    CHECK(GOT(S(boxed_error)(out, TEXT("12"))) == 0 && out[0] == 12 && live == before);

    /* A panic while an error is printed, or dropped when its text exists already: no text, no object, no leak. */
    const char *faults[3] = {"panics", "fails", "panics when dropped"};
    for (int i = 0; i < 3; i++) {
        memcpy(out, untouched, sizeof out);
        memcpy(storage, empty_storage, sizeof storage);
        CHECK(GOT(S(token_or_fault)(out, token, faults[i], strlen(faults[i]))) == 2 && live == before);
        CHECK(memcmp(out, untouched, sizeof out) == 0 && memcmp(storage, empty_storage, sizeof storage) == 0);
    }
    /* The object of the same function still arrives, and is dropped once. */
    CHECK(GOT(S(token_or_fault)(out, token, NULL, 0)) == 0 && out[0] == 1 && live == before + 1);
    CHECK(S(Token__drop)(token).status == 0 && live == before);
    return 0;
}
