// Times one function of one Bench file compiled (`--engine wasm` in the interp-speed wasm runner) at a
// small and a large argument list, as scripts/interp-speed/time.mjs's timeBench does: the difference
// of the medians over the difference in units. See README.md.
//
//   node scripts/peg-profile/time-variant.mjs <file.bench> <fn> <args small> <args large> <units small> <units large> [--samples N] [--depth N] [--liftoff]
//
// <args …> is a JSON array, or @<path> to read one from a file. Times V8's steady state (--no-liftoff) unless
// --liftoff; RUNNER=<runner.wasm> names another runner.

import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../web/compiled.js";
import { wasmMode } from "../interp-speed/wasm-mode.mjs";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const argv = process.argv.slice(2);
const MODE = wasmMode(argv); // before the runner compiles
const flag = (name, dflt) => {
  const i = argv.indexOf(name);
  if (i < 0) return dflt;
  const v = argv[i + 1];
  argv.splice(i, 2);
  return v;
};
const SAMPLES = Number(flag("--samples", "3"));
const DEPTH = flag("--depth", null);
const [file, fn, aS, aL, uS, uL] = argv;
const argsOf = (a) => (a.startsWith("@") ? readFileSync(a.slice(1), "utf8") : a);

const WASM = process.env.RUNNER ?? join(root, "target/interp-speed/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm");
const box = {};
box.x = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(WASM)), coreImports(() => box.x)).exports;
const w = box.x;
const src = readFileSync(file, "utf8");

function run(args) {
  const cmd = ["bench", "run", "file.bench", fn, args, "--engine", "wasm", "--steps", "100000000000", "--cells", "100000000000", ...(DEPTH ? ["--depth", DEPTH] : [])];
  const req = new TextEncoder().encode([...cmd, src].join("\0"));
  const p = w.alloc(req.length);
  new Uint8Array(w.memory.buffer, p, req.length).set(req);
  const t0 = process.hrtime.bigint();
  const k = Number(w.run(p, req.length));
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  const text = new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.out_ptr(), Math.abs(k)));
  if (k < 0) throw new Error(`${file} ${fn}: ${text}`);
  const note = new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.note_ptr(), w.note_len()));
  if (note) throw new Error(`${file} ${fn} ran interpreted: ${note}`);
  return { ms, text: text.trim() };
}

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};
const small = [];
const large = [];
let result;
for (let i = 0; i < SAMPLES; i++) {
  small.push(run(argsOf(aS)).ms);
  const r = run(argsOf(aL));
  large.push(r.ms);
  result = r.text;
}
const perUs = ((median(large) - median(small)) * 1e3) / (Number(uL) - Number(uS));
const shown = perUs >= 1 ? `${perUs.toFixed(1)} us` : `${(perUs * 1e3).toFixed(1)} ns`;
console.log(`${file.split("/").pop()} ${fn}: ${shown} a unit (small ${median(small).toFixed(1)} ms, large ${median(large).toFixed(1)} ms, ${SAMPLES} samples, ${MODE}) -> ${result}`);
