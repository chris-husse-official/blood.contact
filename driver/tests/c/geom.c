/* Objects live in storage this program allocates, plain values arrive and leave as words. */
#include "check.h"

typedef struct Polygon Polygon;
typedef struct DropCounter DropCounter;
typedef struct { double x, y; } Point;
#define G(name) __blood_geom__##name
Reply G(midpoint)(uint64_t *out, uint64_t a0, uint64_t a1, uint64_t b0, uint64_t b1);
Reply G(DropCounter__new)(DropCounter *slot);
Reply G(DropCounter__drops)(const DropCounter *self);
Reply G(DropCounter__drop)(DropCounter *self);
Reply G(Polygon__new)(uint64_t *out, Polygon *slot, const char *name, uint64_t len);
Reply G(Polygon__count_drop)(Polygon *self, const DropCounter *counter);
Reply G(Polygon__push)(Polygon *self, uint64_t p0, uint64_t p1);
Reply G(Polygon__extend)(Polygon *self, const Point *ps, uint64_t len);
Reply G(Polygon__set)(Polygon *self, uint64_t i, uint64_t p0, uint64_t p1);
Reply G(Polygon__len)(const Polygon *self);
Reply G(Polygon__area)(uint64_t *out, const Polygon *self);
Reply G(Polygon__winding)(const Polygon *self);
Reply G(Polygon__name)(uint64_t *out, const Polygon *self);
Reply G(Polygon__point)(uint64_t *out, const Polygon *self, uint64_t i);
Reply G(Polygon__touch)(const Polygon *self);
Reply G(Polygon__touches)(const Polygon *self);
Reply G(Polygon__drop)(Polygon *self);

int main(void) {
    uint64_t out[4];
    unsigned char untouched[256];
    Polygon *p = malloc(256), *other = malloc(256);
    DropCounter *drops = malloc(8);

    /* An error: status 1, the error's words, and the slot untouched. */
    memset(p, 0xAB, 256);
    memset(untouched, 0xAB, 256);
    CHECK(GOT(G(Polygon__new)(out, p, NULL, 0)) == 1 && out[0] == 1);
    CHECK(memcmp(p, untouched, 256) == 0);

    /* Text with a multi-byte character and a NUL inside crosses both ways, without a copy on the way back. */
    CHECK(GOT(G(Polygon__new)(out, p, "h\xC3\xA9\0x", 5)) == 0);
    CHECK(GOT(G(Polygon__name)(out, p)) == 0 && out[1] == 5 && memcmp((char *)(uintptr_t)out[0], "h\xC3\xA9\0x", 5) == 0);
    uint64_t text = out[0];
    CHECK(GOT(G(Polygon__name)(out, p)) == 0 && out[0] == text);

    CHECK(GOT(G(Polygon__area)(out, p)) == 1 && out[0] == 0 && out[1] == 0);
    CHECK(GOT(G(Polygon__winding)(p)) == 0 && out[0] == 2);

    uint64_t first[2] = {f64_bits(0), f64_bits(0)};
    Point rest[2] = {{4, 0}, {4, 3}};
    CHECK(GOT(G(Polygon__push)(p, first[0], first[1])) == 0);
    CHECK(GOT(G(Polygon__extend)(p, NULL, 0)) == 0);
    CHECK(GOT(G(Polygon__extend)(p, rest, 2)) == 0);
    CHECK(GOT(G(Polygon__len)(p)) == 0 && out[0] == 3);
    CHECK(GOT(G(Polygon__area)(out, p)) == 0 && out[0] == f64_bits(6));
    CHECK(GOT(G(Polygon__winding)(p)) == 0 && out[0] == 1);
    CHECK(GOT(G(Polygon__point)(out, p, 2)) == 0 && out[0] == 1 && out[1] == f64_bits(4) && out[2] == f64_bits(3));
    CHECK(GOT(G(Polygon__point)(out, p, 3)) == 0 && out[0] == 0);
    uint64_t same[2] = {f64_bits(4), f64_bits(3)};
    CHECK(GOT(G(Polygon__set)(p, 2, same[0], same[1])) == 0 && GOT(G(Polygon__set)(p, 3, same[0], same[1])) == 2);

    uint64_t a[2] = {f64_bits(1), f64_bits(-2)}, b[2] = {f64_bits(2), f64_bits(4)};
    CHECK(GOT(G(midpoint)(out, a[0], a[1], b[0], b[1])) == 0 && out[0] == f64_bits(1.5) && out[1] == f64_bits(1));

    /* A change through a shared borrow stays in the caller's storage. */
    CHECK(GOT(G(Polygon__touch)(p)) == 0 && GOT(G(Polygon__touch)(p)) == 0);
    CHECK(GOT(G(Polygon__touches)(p)) == 0 && out[0] == 2);

    /* Drops are counted per object. */
    CHECK(GOT(G(DropCounter__new)(drops)) == 0);
    CHECK(GOT(G(Polygon__new)(out, other, "other", 5)) == 0);
    CHECK(GOT(G(Polygon__count_drop)(p, drops)) == 0);
    CHECK(G(Polygon__drop)(other).status == 0);
    CHECK(GOT(G(DropCounter__drops)(drops)) == 0 && out[0] == 0);
    CHECK(G(Polygon__drop)(p).status == 0);
    CHECK(GOT(G(DropCounter__drops)(drops)) == 0 && out[0] == 1);
    CHECK(G(DropCounter__drop)(drops).status == 0);
    free(p); free(other); free(drops);
    return 0;
}
