// How deep compiled Bench calls can go before the wasm engine's own stack runs out, by frame
// width: the numbers behind `bench_wasm::engine::{STACK_BYTES, FRAME_BASE_BYTES, LOCAL_BYTES}`.
// Runs a recursive function with K f64 locals live across the call through the check cdylib
// (build: cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev), unguarded
// (`bare`: no ceiling, no stack rule, no bench-eval reference, which would use the same stack), at
// growing depth budgets, on the main thread and in a Worker. The deepest budget that still ran
// compiled is the engine's limit for that frame; past it the thin layer's `call` catches the
// RangeError and the run repeats on the interpreter ("interpreted: compiled code threw").
// Prints one JSON line: for each K, the widest frame's local count (as the core counts it) and
// the deepest depth. Usage: node scripts/compiled-depth/measure.mjs
// Method: scripts/cpu-depth/ (the same idea for the CPU tier).
import { readFileSync } from "node:fs";
import { Worker, isMainThread, parentPort } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../web/compiled.js";

const WASM = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/wasm-dev/bench_wasm_check.wasm", import.meta.url));
const WIDTHS = [0, 5, 15, 30, 60, 120];

/** A recursion with `k` f64 locals live across the call (`k` = 0 is the plain counter). */
function source(k) {
  const names = Array.from({ length: k }, (_, i) => `a${i}`);
  const lets = names.map((n, i) => `let ${n} = x * ${i + 1}.5 + 1.0`).join("\n");
  const sum = ["x", ...names].join(" + ");
  return `bench 1\nfn down(n: int, x: f64) -> f64 {\n${lets}\nif n == 0 { return ${sum} }\nreturn down(n - 1, x + 1.0) + ${sum} }\n`;
}

function core() {
  const box = { x: null };
  const inst = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(WASM)), coreImports(() => box.x));
  box.x = inst.exports;
  return inst.exports;
}

function ask(x, req) {
  const bytes = new TextEncoder().encode(JSON.stringify(req));
  const p = x.check_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const n = x.check_case(p, bytes.length);
  return new TextDecoder().decode(new Uint8Array(x.memory.buffer, x.check_out(), n).slice());
}

/** Whether a budget of `d` ran compiled, and the widest frame's locals. */
function runs(x, src, d) {
  const r = ask(x, { src, entry: "down", args: [d - 5, 1.0], depth: d + 5, steps: 1e10, bare: true });
  return { ok: r.startsWith("ok compiled"), locals: Number(/locals (-?\d+)/.exec(r)?.[1] ?? -1) };
}

/** The deepest budget that ran compiled, to within 1%: doubling, then bisection. */
function deepest(x, k, cap = 2_000_000) {
  const src = source(k);
  let lo = 0;
  let hi = 100;
  let locals = -1;
  while (hi <= cap) {
    const r = runs(x, src, hi);
    locals = r.locals;
    if (!r.ok) break;
    lo = hi;
    hi *= 2;
  }
  while (hi - lo > Math.max(10, lo / 100)) {
    const mid = Math.floor((lo + hi) / 2);
    if (runs(x, src, mid).ok) lo = mid;
    else hi = mid;
  }
  return { k, locals, depth: lo };
}

const all = (x) => WIDTHS.map((k) => deepest(x, k));

if (isMainThread) {
  const here = all(core());
  const there = await new Promise((res, rej) => {
    const w = new Worker(fileURLToPath(import.meta.url));
    w.on("message", res);
    w.on("error", rej);
  });
  console.log(JSON.stringify({ node: process.version, mainThread: here, worker: there }));
} else {
  parentPort.postMessage(all(core()));
}
