#include "check.h"

typedef struct Polygon Polygon;
Reply __blood_geom__Polygon__new(uint64_t *out, Polygon *slot, const char *name, uint64_t len);
Reply __blood_geom__Polygon__point_or_panic(uint64_t *out, const Polygon *self, uint64_t i);
Reply __blood_geom__Polygon__drop(Polygon *self);

int main(void) {
    Polygon *p = malloc(4096);
    uint64_t out[2];
    if (__blood_geom__Polygon__new(out, p, "p", 1).status != 0) return 1;
    int panicked = (int)__blood_geom__Polygon__point_or_panic(out, p, 99).status;
    /* The object survives a panic in a method that only borrowed it. */
    int alive = __blood_geom__Polygon__drop(p).status == 0;
    free(p);
    printf("status %d, then %d\n", panicked, alive);
    return 0;
}
