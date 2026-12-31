// Uses the library of `web.blood` as a page does: `node web.mjs library.wasm`.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";

const module = await WebAssembly.compile(await readFile(process.argv[2]));
assert.deepEqual(WebAssembly.Module.imports(module), []);
const { exports } = await WebAssembly.instantiate(module, {});

const n = 100_000n;
const wanted = (n * (n - 1n)) / 2n + n * n + n + 2n * n;
const pages = () => exports.memory.buffer.byteLength / 65536;
const before = pages();
assert.equal(exports.texts_and_lists(Number(n)), wanted);
assert.ok(pages() > before);
// What the first call took from the memory, later ones use again.
exports.texts_and_lists(Number(n));
const settled = pages();
for (let i = 0; i < 100; i++) assert.equal(exports.texts_and_lists(Number(n)), wanted);
assert.equal(pages(), settled);

// A panic leaves the instance as it was in the middle of a call. Nobody may use it again.
assert.throws(() => exports.panics(), WebAssembly.RuntimeError);
assert.throws(() => exports.texts_and_lists(1), WebAssembly.RuntimeError);
console.log(`${settled} pages, no imports`);
