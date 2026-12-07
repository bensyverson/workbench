// One compiled run on the experiment runner built with fm-experiment.patch applied, under EXP=<bits>
// (and STRIP=<bits>): how many index checks and uniqueness tests the encoder left out of the module
// (the runner's `exp_hits` export), and the result, which must equal the run with EXP=0. See README.md.
//
//   EXP=<bits> node scripts/lir-counts/exp-hits.mjs <file.bench> <fn> <args JSON>

import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../web/compiled.js";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const [file, fn, args] = process.argv.slice(2);
const wasm = join(root, "target/interp-speed-exp/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm");
const box = {};
box.x = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(wasm)), coreImports(() => box.x)).exports;
const w = box.x;
if (!w.exp_hits) throw new Error("this runner was not built with fm-experiment.patch applied");
w.set_strip((Number(process.env.EXP ?? 0) << 2) | Number(process.env.STRIP ?? 0));
const cmd = ["bench", "run", "file.bench", fn, args, "--engine", "wasm", "--steps", "100000000000", "--cells", "100000000000"];
const req = new TextEncoder().encode([...cmd, readFileSync(file, "utf8")].join("\0"));
const p = w.alloc(req.length);
new Uint8Array(w.memory.buffer, p, req.length).set(req);
const k = Number(w.run(p, req.length));
const text = new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.out_ptr(), Math.abs(k))).trim();
const note = new TextDecoder().decode(new Uint8Array(w.memory.buffer, w.note_ptr(), w.note_len()));
const h = w.exp_hits();
console.log(`exp ${process.env.EXP ?? 0}: index checks out ${h & 0xffff}, uniqueness tests out ${h >>> 16}; ${k < 0 ? "ERROR " : ""}${text}${note ? ` (ran interpreted: ${note})` : ""}`);
