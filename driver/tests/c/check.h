#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define CHECK(cond) \
    do { if (!(cond)) { printf("%s:%d: %s\n", __FILE__, __LINE__, #cond); exit(1); } } while (0)

/* What every wrapper returns. `word` is the first word of the result, the others are in `out[1]` and on. */
typedef struct { uint64_t status, word; } Reply;

/* The status of the call. The whole result is in `out` afterwards. */
#define GOT(call) got(out, call)
static inline uint64_t got(uint64_t *out, Reply r) { if (r.status < 2) out[0] = r.word; return r.status; }

static inline uint64_t f64_bits(double d) { uint64_t w; memcpy(&w, &d, 8); return w; }
static inline uint64_t f32_bits(float f) { uint32_t w; memcpy(&w, &f, 4); return w; }
