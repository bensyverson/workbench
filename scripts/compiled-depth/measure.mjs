// How deep compiled Bench calls can go before the wasm engine's own stack runs out: the number
// behind `bench_wasm::engine::DEPTH_CEILING`. Runs a recursive function through the check cdylib
// (build: cargo build -p bench-wasm-check --target wasm32-unknown-unknown --profile wasm-dev) at
// growing depth budgets, on the main thread and in a Worker, and reports the deepest that returned
// before a RangeError ("Maximum call stack size exceeded"). Usage: node scripts/compiled-depth/measure.mjs
// Method: scripts/cpu-depth/ (the same idea for the CPU tier). Compiled frames need the chain of
// wasm frames only, so the limit is the engine's stack (V8's ~1 MB default), not Bench's budget.
import { readFileSync } from "node:fs";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";
import { fileURLToPath } from "node:url";
import { coreImports } from "../../web/compiled.js";

const WASM = fileURLToPath(new URL("../../target/wasm32-unknown-unknown/wasm-dev/bench_wasm_check.wasm", import.meta.url));
const SRC = "bench 1\nfn down(n: int) -> int { if n == 0 { return 0 }\nreturn 1 + down(n - 1) }\nfn main(n: int) -> int { return down(n) }\n";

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

/** The deepest budget (a multiple of `step`) that ran compiled and agreed with bench-eval. */
function deepest(x, step = 250, cap = 200000) {
  let best = 0;
  for (let d = step; d <= cap; d += step) {
    let r;
    try {
      r = ask(x, { src: SRC, entry: "main", args: [d - 5], depth: d + 5, steps: 100000000, bare: true });
    } catch (e) {
      if (e instanceof RangeError) break;
      throw e;
    }
    if (!r.startsWith("ok compiled")) break;
    best = d;
  }
  return best;
}

if (isMainThread) {
  const here = deepest(core());
  const there = await new Promise((res, rej) => {
    const w = new Worker(fileURLToPath(import.meta.url), { workerData: {} });
    w.on("message", res);
    w.on("error", rej);
  });
  console.log(JSON.stringify({ node: process.version, mainThread: here, worker: there }));
} else {
  parentPort.postMessage(deepest(core()));
}
void workerData;
