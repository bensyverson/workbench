// Loads optics.wasm (raw exports, no wasm-bindgen) and wraps the batch call.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const here = dirname(fileURLToPath(import.meta.url));
export const WASM_PATH = join(here, "target/wasm32-unknown-unknown/release/optics.wasm");

export const OUT_WORDS = 9;

/** Instantiates the module (synchronously, as the page would after fetching the bytes). */
export function load(path = WASM_PATH) {
  const bytes = readFileSync(path);
  const { instance } = { instance: new WebAssembly.Instance(new WebAssembly.Module(bytes), {}) };
  return wrap(instance.exports);
}

function wrap(e) {
  return {
    exports: e,
    /** Copies the job in (one boundary crossing in), runs the batch, copies the results out (one crossing out). */
    batch(words, nrays) {
      const jp = e.alloc(words.length);
      const op = e.alloc(nrays * OUT_WORDS);
      new Float64Array(e.memory.buffer, jp, words.length).set(words);
      e.aim_batch(jp, words.length, op);
      return new Float64Array(e.memory.buffer, op, nrays * OUT_WORDS).slice();
    },
    /** Writes the job into memory once; returns a runner that only calls aim_batch (no copying), for timing the compute. */
    prepare(words, nrays) {
      const jp = e.alloc(words.length);
      const op = e.alloc(nrays * OUT_WORDS);
      new Float64Array(e.memory.buffer, jp, words.length).set(words);
      return {
        run: () => e.aim_batch(jp, words.length, op),
        out: () => new Float64Array(e.memory.buffer, op, nrays * OUT_WORDS).slice(),
        // one ray per call: scalars cross the boundary, the system stays in memory
        one(headWords, nsurf) {
          const outp = e.alloc(OUT_WORDS);
          return (k) => {
            const o = headWords + k * 6;
            return e.aim_one(jp, nsurf, words[o], words[o + 1], words[o + 2], words[o + 3], words[o + 4], words[o + 5], outp);
          };
        },
      };
    },
    setHypot: (m) => e.set_hypot(m),
  };
}
