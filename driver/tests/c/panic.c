#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct Polygon Polygon;
uint8_t __blood_geom__Polygon__new(uint64_t *out, Polygon *slot, const char *name, uint64_t len);
uint8_t __blood_geom__Polygon__point_or_panic(uint64_t *out, const Polygon *self, uint64_t i);
uint8_t __blood_geom__Polygon__drop(Polygon *self);

int main(void) {
    Polygon *p = malloc(4096);
    uint64_t out[2];
    if (__blood_geom__Polygon__new(out, p, "p", 1) != 0) return 1;
    int panicked = __blood_geom__Polygon__point_or_panic(out, p, 99);
    /* The object survives a panic in a method that only borrowed it. */
    int alive = __blood_geom__Polygon__drop(p) == 0;
    free(p);
    printf("status %d, then %d\n", panicked, alive);
    return 0;
}
