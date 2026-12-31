/* Objects live in storage this program allocates, results arrive as words. */
#include "check.h"

typedef struct Polygon Polygon;
typedef struct DropCounter DropCounter;
typedef struct { double x, y; } Point;
#define G(name) __blood_geom__##name
uint8_t G(midpoint)(uint64_t *out, const uint64_t *a, const uint64_t *b);
uint8_t G(DropCounter__new)(uint64_t *out, DropCounter *slot);
uint8_t G(DropCounter__drops)(uint64_t *out, const DropCounter *self);
uint8_t G(DropCounter__drop)(DropCounter *self);
uint8_t G(Polygon__new)(uint64_t *out, Polygon *slot, const char *name, uint64_t len);
uint8_t G(Polygon__count_drop)(uint64_t *out, Polygon *self, const DropCounter *counter);
uint8_t G(Polygon__push)(uint64_t *out, Polygon *self, const uint64_t *p);
uint8_t G(Polygon__extend)(uint64_t *out, Polygon *self, const Point *ps, uint64_t len);
uint8_t G(Polygon__set)(uint64_t *out, Polygon *self, uint64_t i, const uint64_t *p);
uint8_t G(Polygon__len)(uint64_t *out, const Polygon *self);
uint8_t G(Polygon__area)(uint64_t *out, const Polygon *self);
uint8_t G(Polygon__winding)(uint64_t *out, const Polygon *self);
uint8_t G(Polygon__name)(uint64_t *out, const Polygon *self);
uint8_t G(Polygon__point)(uint64_t *out, const Polygon *self, uint64_t i);
uint8_t G(Polygon__touch)(uint64_t *out, const Polygon *self);
uint8_t G(Polygon__touches)(uint64_t *out, const Polygon *self);
uint8_t G(Polygon__drop)(Polygon *self);

int main(void) {
    uint64_t out[4];
    unsigned char untouched[256];
    Polygon *p = malloc(256), *other = malloc(256);
    DropCounter *drops = malloc(8);

    /* An error: status 1, the error's words, and the slot untouched. */
    memset(p, 0xAB, 256);
    memset(untouched, 0xAB, 256);
    CHECK(G(Polygon__new)(out, p, NULL, 0) == 1 && out[0] == 1);
    CHECK(memcmp(p, untouched, 256) == 0);

    /* Text with a multi-byte character and a NUL inside crosses both ways, without a copy on the way back. */
    CHECK(G(Polygon__new)(out, p, "h\xC3\xA9\0x", 5) == 0);
    CHECK(G(Polygon__name)(out, p) == 0 && out[1] == 5 && memcmp((char *)(uintptr_t)out[0], "h\xC3\xA9\0x", 5) == 0);
    uint64_t text = out[0];
    CHECK(G(Polygon__name)(out, p) == 0 && out[0] == text);

    CHECK(G(Polygon__area)(out, p) == 1 && out[0] == 0 && out[1] == 0);
    CHECK(G(Polygon__winding)(out, p) == 0 && out[0] == 2);

    uint64_t first[2] = {f64_bits(0), f64_bits(0)};
    Point rest[2] = {{4, 0}, {4, 3}};
    CHECK(G(Polygon__push)(out, p, first) == 0);
    CHECK(G(Polygon__extend)(out, p, NULL, 0) == 0);
    CHECK(G(Polygon__extend)(out, p, rest, 2) == 0);
    CHECK(G(Polygon__len)(out, p) == 0 && out[0] == 3);
    CHECK(G(Polygon__area)(out, p) == 0 && out[0] == f64_bits(6));
    CHECK(G(Polygon__winding)(out, p) == 0 && out[0] == 1);
    CHECK(G(Polygon__point)(out, p, 2) == 0 && out[0] == 1 && out[1] == f64_bits(4) && out[2] == f64_bits(3));
    CHECK(G(Polygon__point)(out, p, 3) == 0 && out[0] == 0);
    uint64_t same[2] = {f64_bits(4), f64_bits(3)};
    CHECK(G(Polygon__set)(out, p, 2, same) == 0 && G(Polygon__set)(out, p, 3, same) == 2);

    uint64_t a[2] = {f64_bits(1), f64_bits(-2)}, b[2] = {f64_bits(2), f64_bits(4)};
    CHECK(G(midpoint)(out, a, b) == 0 && out[0] == f64_bits(1.5) && out[1] == f64_bits(1));

    /* A change through a shared borrow stays in the caller's storage. */
    CHECK(G(Polygon__touch)(out, p) == 0 && G(Polygon__touch)(out, p) == 0);
    CHECK(G(Polygon__touches)(out, p) == 0 && out[0] == 2);

    /* Drops are counted per object. */
    CHECK(G(DropCounter__new)(out, drops) == 0);
    CHECK(G(Polygon__new)(out, other, "other", 5) == 0);
    CHECK(G(Polygon__count_drop)(out, p, drops) == 0);
    CHECK(G(Polygon__drop)(other) == 0);
    CHECK(G(DropCounter__drops)(out, drops) == 0 && out[0] == 0);
    CHECK(G(Polygon__drop)(p) == 0);
    CHECK(G(DropCounter__drops)(out, drops) == 0 && out[0] == 1);
    CHECK(G(DropCounter__drop)(drops) == 0);
    free(p); free(other); free(drops);
    return 0;
}
