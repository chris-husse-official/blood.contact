import { load, same } from "./check.mjs";

const { call, view } = load("wide");
const wrapped = (n) => BigInt.asUintN(64, n);
const MAX = 2n ** 32n - 1n, MIN = -(2n ** 31n);

/** The 64-bit elements of a list, given by its status and three words. */
function list([status, start, length, capacity]) {
  same(status, 0n);
  if (capacity < length) throw new Error("less capacity than elements");
  return Array.from({ length: Number(length) }, (_, i) => view().getBigUint64(Number(start) + 8 * i, true));
}

same(list(call("places", 3, 3)), [MAX, MAX - 1n, MAX - 2n]);
same(list(call("steps", 3, 2)), [wrapped(MIN), wrapped(MIN + 1n)]);
same(call("places", 3, 0).slice(2), [0n, 0n]);
same(list(call("places", 3, 100_000)).at(-1), MAX - 99_999n);

const PANICKED = [2n];
same(call("same", 1, MAX), [0n, MAX]);
same(call("same", 1, MAX + 1n), PANICKED);
same(call("same", 1, 2n ** 64n - 1n), PANICKED);
same(call("signed", 1, MIN), [0n, wrapped(MIN)]);
same(call("signed", 1, MIN - 1n), PANICKED);
same(call("signed", 1, 2n ** 31n), PANICKED);

// The same as words of a struct.
same(call("turned", 2, 7n, -1n), [0n, MAX, 7n]);
same(call("turned", 2, MAX + 1n, 0n), PANICKED);
same(call("turned", 2, 0n, wrapped(MIN - 1n)), PANICKED);

// A length that is too long is refused before anything is read.
same(call("length", 1, 0, 2n ** 32n), PANICKED);
same(call("length", 1, 0, 0n), [0n, 0n]);
