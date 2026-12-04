// Timing: JS parser vs wasm in node, on the round7 optics file and a synthetic ~10k-line file.
// Run (one fresh process per sample, so "cold" is the first call after import):
//   node spike/rust/bench-parse/measure.mjs optics    # prints one JSON line
//   node spike/rust/bench-parse/measure.mjs synth
// It also writes target/synth10k.bench for the native benchmark.

import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join, resolve } from "node:path";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = resolve(here, "../../..");
const which = process.argv[2] ?? "optics";

const optics = readFileSync(join(root, "scripts/bench-lang-trial/legs/round7/optics-sonnet/optics.bench"), "utf8");
function synth() {
  // The optics file without its edition and `use` lines, repeated to about 10,000 lines.
  const body = optics.split("\n").filter((l) => !l.startsWith("bench 1") && !l.startsWith("use ")).join("\n");
  const n = Math.ceil(10000 / body.split("\n").length);
  return "bench 1\n" + Array(n).fill(body).join("\n");
}
const src = which === "synth" ? synth() : optics;
mkdirSync(join(here, "target"), { recursive: true });
writeFileSync(join(here, "target/synth10k.bench"), synth());
const runs = which === "synth" ? 30 : 400;

const ms = () => Number(process.hrtime.bigint()) / 1e6;
const median = (a) => [...a].sort((x, y) => x - y)[a.length >> 1];
/** Times `fn` once cold, then `runs` times. */
function time(fn) {
  let t = ms();
  fn();
  const cold = ms() - t;
  const w = [];
  for (let i = 0; i < runs; i++) { t = ms(); fn(); w.push(ms() - t); }
  return { cold, warm: median(w) };
}

const result = { file: which, lines: src.split("\n").length, bytes: src.length };

// JS parser: import time is not counted; "cold" is the first parseBench call.
const { parseBench } = await import(join(root, "kit/bench/parser.js"));
result.js = time(() => parseBench(src));

// wasm: instantiate separately, then the same cold/warm split for parse+JSON.parse and for parse alone.
const { loadFromDisk } = await import("./shim.js");
let t = ms();
const wasm = await loadFromDisk();
result.wasmLoadMs = ms() - t;
result.wasmFull = time(() => wasm.parseBench(src)); // copy in, parse, serialize, decode, JSON.parse
result.wasmRawJson = time(() => wasm.parseRaw(src)); // as above without JSON.parse
// Parse alone, timed inside the wasm module over many iterations (no JSON, no tree transfer).
const iters = which === "synth" ? 20 : 400;
wasm.parseOnly(src, 2);
t = ms();
wasm.parseOnly(src, iters);
result.wasmParseOnlyMs = (ms() - t) / iters;
console.log(JSON.stringify(result));
