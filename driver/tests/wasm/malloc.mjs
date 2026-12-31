import { load, same } from "./check.mjs";

// A `malloc` that takes the pages it hands out from the module's memory, and knows every block.
const blocks = new Map();
const wrong = [];
let end = 0, room = 0, allocated = 0;
const { call, memory } = load("wide", (exports) => {
  const alloc = (size, align = 16) => {
    const { memory } = exports();
    if (end + align + size > room) {
      const start = memory.grow(Math.ceil((size + align) / 65536)) * 65536;
      if (start !== room) end = start;
      room = memory.buffer.byteLength;
    }
    const at = Math.ceil(end / align) * align;
    end = at + size;
    // Whatever the memory held before: nobody may rely on zeros.
    new Uint8Array(memory.buffer, at, size).fill(0xa5);
    blocks.set(at, size);
    allocated += 1;
    return at;
  };
  const free = (at) => {
    if (at !== 0 && !blocks.delete(at)) wrong.push(at);
  };
  return {
    malloc: (size) => alloc(size),
    calloc: (n, size) => {
      const at = alloc(n * size);
      new Uint8Array(exports().memory.buffer, at, n * size).fill(0);
      return at;
    },
    realloc: (old, size) => {
      const at = alloc(size);
      const bytes = new Uint8Array(exports().memory.buffer);
      bytes.copyWithin(at, old, old + Math.min(size, blocks.get(old)));
      free(old);
      return at;
    },
    posix_memalign: (out, align, size) => {
      new DataView(exports().memory.buffer).setUint32(out, alloc(size, align), true);
      return 0;
    },
    free,
  };
});

for (const n of [1, 100, 50_000]) {
  same(call("sum", 1, n), [0n, (BigInt(n) * BigInt(n - 1)) / 2n + 1n]);
}
if (allocated < 9) throw new Error(`only ${allocated} blocks came from malloc`);
same([blocks.size, wrong], [0, []]);
// Every page that the module has was there at the start or is one of `malloc`.
same(memory.buffer.byteLength, room);

// A list is one block, and the caller's.
const before = allocated;
const [status, start, length, capacity] = call("list", 3, 1000);
same([status, length, capacity, allocated - before], [0n, 1000n, 1000n, 1]);
same([blocks.size, blocks.get(Number(start))], [1, 4000]);
