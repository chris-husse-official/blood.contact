#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(cond) \
    do { if (!(cond)) { printf("%s:%d: %s\n", __FILE__, __LINE__, #cond); exit(1); } } while (0)

static inline uint64_t f64_bits(double d) { uint64_t w; memcpy(&w, &d, 8); return w; }
static inline uint64_t f32_bits(float f) { uint32_t w; memcpy(&w, &f, 4); return w; }
