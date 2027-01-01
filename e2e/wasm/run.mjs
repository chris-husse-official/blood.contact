// Runs a program for wasm32-wasip1 in node: `node run.mjs program.wasm [argument..]`. It ends with the program's
// status, or with 134, like a program that a signal ends, if a trap stops it.
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";

const [path, ...args] = process.argv.slice(2);
const wasi = new WASI({ version: "preview1", args: [path, ...args], env: {}, returnOnExit: true });
const { instance } = await WebAssembly.instantiate(await readFile(path), wasi.getImportObject());
try {
    process.exitCode = wasi.start(instance);
} catch (e) {
    if (!(e instanceof WebAssembly.RuntimeError)) throw e;
    console.error(`wasm trap: ${e.message}`);
    process.exitCode = 134;
}
