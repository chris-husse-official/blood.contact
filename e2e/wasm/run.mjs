// Runs a program for wasm32-wasip1 in node: `node run.mjs program.wasm [argument..]`. It ends with the program's
// status, or with 134, like a program that a signal ends, if a trap stops it.
import { readFile } from "node:fs/promises";
import { WASI } from "node:wasi";

const [path, ...args] = process.argv.slice(2);
const wasi = new WASI({ version: "preview1", args: [path, ...args], env: {}, returnOnExit: true });
const imports = wasi.getImportObject();
// Node waits for whole milliseconds and drops the rest, so a program wakes up before its time. For one time, which is what
// `sleep` of Rust asks for, wait as the system does.
const { poll_oneoff } = imports.wasi_snapshot_preview1;
const nobody = new Int32Array(new SharedArrayBuffer(4));
imports.wasi_snapshot_preview1.poll_oneoff = (questions, answers, count, done) => {
    const memory = new DataView(instance.exports.memory.buffer);
    const isClock = memory.getUint8(questions + 8) === 0, isAbsolute = memory.getUint16(questions + 40, true) & 1;
    if (count !== 1 || !isClock || isAbsolute) return poll_oneoff(questions, answers, count, done);
    Atomics.wait(nobody, 0, 0, Number(memory.getBigUint64(questions + 24, true)) / 1e6);
    const event = new Uint8Array(memory.buffer, answers, 32).fill(0);
    event.set(new Uint8Array(memory.buffer, questions, 8));
    memory.setUint32(done, 1, true);
    return 0;
};
const { instance } = await WebAssembly.instantiate(await readFile(path), imports);
try {
    process.exitCode = wasi.start(instance);
} catch (e) {
    if (!(e instanceof WebAssembly.RuntimeError)) throw e;
    console.error(`wasm trap: ${e.message}`);
    process.exitCode = 134;
}
