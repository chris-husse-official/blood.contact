import { load, same } from "./check.mjs";

// A `malloc` with pages of its own, which the allocator of the crate must leave alone.
const blocks = new Map();
let end = 0, room = 0;
const { call, memory, view, global } = load("wide", (exports) => ({
  malloc: (size) => {
    const { memory } = exports();
    if (end + size > room) {
      end = memory.grow(Math.ceil(size / 65536)) * 65536;
      room = memory.buffer.byteLength;
    }
    const at = end;
    end = (at + size + 15) & ~15;
    blocks.set(at, size);
    return at;
  },
  free: (at) => {
    if (!blocks.delete(at)) throw new Error(`${at} is no block of malloc`);
  },
}));

// Blood's allocator reads this before it takes its first page.
same(new Uint8Array(memory.buffer)[global("__blood_foreign_heap")], 1);

// What Blood gets is a block of `malloc`, and the crate has freed its own.
const before = call("live", 1);
const kept = [];
for (const n of [1, 1000, 100_000, 7]) {
  const [status, start, length] = call("list", 3, n);
  same([status, length, blocks.get(Number(start))], [0n, BigInt(n), 4 * n]);
  kept.push([Number(start), n]);
}
same(call("live", 1), before);
for (const [start, n] of kept) {
  for (const i of [0, n - 1]) same(view().getUint32(start + 4 * i, true), i);
}
