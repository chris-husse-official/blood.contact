import { load, same } from "./check.mjs";

let end = 0;
const { call } = load("wide", (exports) => ({
  malloc: (size) => {
    const { memory } = exports();
    end ||= memory.grow(16) * 65536;
    const at = end;
    end = (at + size + 15) & ~15;
    return at;
  },
  calloc: () => 0,
  realloc: () => 0,
  posix_memalign: () => 12,
  free: () => {},
}));

same(call("has_threads", 1), [0n, 0n]);
