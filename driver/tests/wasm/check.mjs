// Loads the module that is the first argument, and calls its wrappers as Blood does.
import { readFileSync } from "node:fs";
import { WASI } from "node:wasi";

const module = new WebAssembly.Module(readFileSync(process.argv[2]));

/** `env` may need the module's exports, which exist only after it has been given: it gets a function for them. */
export function load(crate, env = () => ({})) {
  let instance;
  const wasi = new WASI({ version: "preview1", returnOnExit: true });
  const imports = { ...wasi.getImportObject(), env: env(() => instance.exports) };
  // That of `node` only works for a program.
  imports.wasi_snapshot_preview1.clock_time_get = (_clock, _precision, at) => {
    new DataView(instance.exports.memory.buffer).setBigUint64(at, process.hrtime.bigint(), true);
    return 0;
  };
  instance = new WebAssembly.Instance(module, imports);
  const { memory, __stack_pointer: stack } = instance.exports;
  const view = () => new DataView(memory.buffer);
  const u64 = (at) => view().getBigUint64(at, true);
  return {
    view,
    memory,
    /** The address of a static. */
    global: (name) => instance.exports[name].value,
    /** The status of a call, and the `words` words of its result, unless it panicked. A `Reply` is written to an address. */
    call(name, words, ...args) {
      const top = stack.value;
      const reply = (top - 256) & ~15, out = reply + 16;
      stack.value = reply;
      const first = words > 1 ? [reply, out] : [reply];
      instance.exports[`__blood_${crate}__${name}`](...first, ...args);
      stack.value = top;
      if (u64(reply) === 2n) return [2n];
      const got = Array.from({ length: words }, (_, i) => (i === 0 ? u64(reply + 8) : u64(out + 8 * i)));
      return [u64(reply), ...got];
    },
  };
}

export function same(got, want) {
  const show = (x) => JSON.stringify(x, (_, v) => (typeof v === "bigint" ? `${v}n` : v));
  if (show(got) !== show(want)) throw new Error(`${show(got)} instead of ${show(want)}`);
}
