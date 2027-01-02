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

const unwinds = process.env.RUSTFLAGS?.includes("panic=unwind") ?? false;
same(call("guarded", 1, 1), [0n, 1n]);
same(call("ended", 1), [0n, 1n]);
let got;
try {
  got = call("guarded", 1, 2);
} catch (e) {
  if (!(e instanceof WebAssembly.RuntimeError)) throw e;
  got = "trap";
}
same(got, unwinds ? [2n] : "trap");
same(call("ended", 1), [0n, unwinds ? 2n : 1n]);
