import { load, same } from "./check.mjs";

// Nothing is freed: the script ends soon.
let end = 0, room = 0;
const { call, view } = load("wide", (exports) => {
  const alloc = (size, align = 16) => {
    const { memory } = exports();
    if (end + align + size > room) {
      end = memory.grow(Math.ceil((size + align) / 65536)) * 65536;
      room = memory.buffer.byteLength;
    }
    const at = Math.ceil(end / align) * align;
    end = at + size;
    return at;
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
      new Uint8Array(exports().memory.buffer).copyWithin(at, old, old + size);
      return at;
    },
    posix_memalign: (out, align, size) => {
      new DataView(exports().memory.buffer).setUint32(out, alloc(size, align), true);
      return 0;
    },
    free: () => {},
  };
});

const start = (times) => call("0start_late", 1, times)[1];
const NEVER = 2n ** 64n - 1n;
/** The list of operations, which stays where it is from one call to the next, far from both. */
const list = (...operations) => {
  const at = 1024;
  operations.forEach((operation, i) => view().setBigUint64(at + 8 * i, operation, true));
  return [at, BigInt(operations.length)];
};

const [slow, fast, lost] = [start(NEVER), start(5n), start(NEVER)];
same(call("tasks", 1), [0n, 3n]);
same(call("0first", 1, ...list(slow, fast), 0n), [0n, 0n]);
same(call("0first_within", 1, ...list(slow, fast), NEVER), [0n, 2n]);
same(call("0wait_late", 1, fast), [0n, 10n]);
// The time ends, and nothing has.
same(call("0first_within", 1, ...list(slow, lost), 1000n), [0n, 0n]);
same(call("0wait_for", 1, slow, 1000n), [0n, 0n]);
same(call("0cancel", 1, lost), [0n, 0n]);
// One waits while the others go on.
same(call("late", 1, 3n), [0n, 6n]);
same(call("tasks", 1), [0n, 1n]);
same(call("0cancel", 1, slow), [0n, 0n]);
same(call("late", 1, 1n), [0n, 2n]);
same(call("tasks", 1), [0n, 0n]);
