// Probe for leaf 5f7rUc. Loads a Rust core wasm (memory and table exported, as wb-wasm would be
// with --export-table --growable-table), generates a module's bytes at run time that imports the
// core's memory, table, a run-block address and two core functions, puts its functions in the
// core's table, and has the core call them through function pointers.
import { readFileSync } from "node:fs";
import { Worker, isMainThread, parentPort, workerData } from "node:worker_threads";

const coreBytes = readFileSync(new URL("./target/wasm32-unknown-unknown/release/probe.wasm", import.meta.url));

const uleb = (n) => { const o = []; do { let b = n & 0x7f; n >>>= 7; if (n) b |= 0x80; o.push(b); } while (n); return o; };
const sleb = (n) => { const o = []; for (;;) { const b = n & 0x7f; n >>= 7; if ((n === 0 && !(b & 0x40)) || (n === -1 && (b & 0x40))) { o.push(b); return o; } o.push(b | 0x80); } };
const str = (s) => [...uleb(s.length), ...Buffer.from(s)];
const vec = (items) => [...uleb(items.length), ...items.flat()];
const section = (id, body) => [id, ...uleb(body.length), ...body];
const I32 = 0x7f, I64 = 0x7e, F64 = 0x7c;
const functype = (ps, rs) => [0x60, ...vec(ps.map((p) => [p])), ...vec(rs.map((r) => [r]))];

// Function body: (ptr i32, n i32) -> f64, locals i:i32 s:f64. `combine` emits s = combine(s, x).
function loopBody(combine, countSteps) {
  const code = [];
  // block $out loop $top
  code.push(0x02, 0x40, 0x03, 0x40);
  // if i >= n br $out
  code.push(0x20, 2, 0x20, 1, 0x4e, 0x0d, 1);
  if (countSteps) {
    // block.steps_left -= 1 ; if < 0 { trap_kind = 1 (steps); trap_site = 7; return 0 }
    code.push(0x23, 0, 0x23, 0, 0x29, 3, 0, 0x42, 1, 0x7d, 0x37, 3, 0); // i64.store(blk, i64.load(blk) - 1)
    code.push(0x23, 0, 0x29, 3, 0, 0x42, 0, 0x53, 0x04, 0x40); // if (load < 0)
    code.push(0x23, 0, 0x41, 1, 0x36, 2, 8); // i32.store offset 8 = 1
    code.push(0x23, 0, 0x41, 7, 0x36, 2, 12); // i32.store offset 12 = 7
    code.push(0x44, ...new Uint8Array(new Float64Array([0]).buffer), 0x0f); // return 0
    code.push(0x0b);
  }
  // x = f64.load(ptr + i*8)
  code.push(0x20, 3); // s
  code.push(0x20, 0, 0x20, 2, 0x41, 3, 0x74, 0x6a, 0x2b, 3, 0);
  code.push(...combine);
  code.push(0x21, 3); // s = ...
  code.push(0x20, 2, 0x41, 1, 0x6a, 0x21, 2); // i++
  code.push(0x0c, 0, 0x0b, 0x0b); // br $top; end loop; end block
  code.push(0x20, 3, 0x0b);
  const locals = vec([[1, I32], [1, F64]]);
  const body = [...locals, ...code];
  return [...uleb(body.length), ...body];
}

function generate(seed) {
  const types = section(1, vec([functype([I32, I32], [F64]), functype([F64], [F64]), functype([F64, F64], [F64])]));
  const imports = section(2, vec([
    [...str("env"), ...str("memory"), 0x02, 0x00, 1],
    [...str("env"), ...str("table"), 0x01, 0x70, 0x00, 1],
    [...str("env"), ...str("block"), 0x03, I32, 0x00],
    [...str("env"), ...str("core_sin"), 0x00, 1],
    [...str("env"), ...str("core_add"), 0x00, 2],
  ]));
  const funcs = section(3, vec([[0], [0], [0]]));
  const exports = section(7, vec([
    [...str("sum_sin"), 0x00, 2],
    [...str("sum_add"), 0x00, 3],
    [...str("sum_inline"), 0x00, 4],
  ]));
  // sum_sin: s = s * seed-free: s + core_sin(x)   (the call takes x on the stack: s, x -> s, sin(x) -> add)
  const sinCall = [0x10, 0, 0xa0];
  const addCall = [0x10, 1];
  const inlineAdd = [0xa0];
  const code = section(10, vec([loopBody(sinCall, true), loopBody(addCall, false), loopBody(inlineAdd, false)]));
  // A custom section whose content is chosen at run time, so the bytes are really generated.
  const custom = section(0, [...str("seed"), ...uleb(seed)]);
  return new Uint8Array([0x00, 0x61, 0x73, 0x6d, 1, 0, 0, 0, ...types, ...imports, ...funcs, ...exports, ...code, ...custom]);
}

function run(label) {
  const out = [];
  const core = new WebAssembly.Instance(new WebAssembly.Module(coreBytes), {}).exports;
  out.push(`core exports: ${Object.keys(core).join(", ")}`);
  const table = core.__indirect_function_table;
  const block = core.run_block();
  const bytes = generate(Date.now() % 1000);
  const t0 = performance.now();
  const mod = new WebAssembly.Module(bytes); // synchronous compile
  const inst = new WebAssembly.Instance(mod, {
    env: { memory: core.memory, table, block: new WebAssembly.Global({ value: "i32", mutable: false }, block), core_sin: core.core_sin, core_add: core.core_add },
  }).exports;
  const t1 = performance.now();
  const base = table.grow(3);
  table.set(base, inst.sum_sin);
  table.set(base + 1, inst.sum_add);
  table.set(base + 2, inst.sum_inline);
  out.push(`${label}: generated ${bytes.length} bytes, sync compile+instantiate ${(t1 - t0).toFixed(3)} ms, table slots ${base}..${base + 2}`);

  const n = 1000;
  const p = core.make_list(n);
  const dv = new DataView(core.memory.buffer);
  dv.setBigInt64(block, 1_000_000n, true);
  let expect = 0; for (let i = 0; i < n; i++) expect += Math.sin(0.001 * i);
  const got = core.call_compiled(base, p, n);
  out.push(`core -> compiled (sum of core_sin over core's list): ${got} vs JS ${expect} (|d| ${Math.abs(got - expect).toExponential(1)}); steps left ${new DataView(core.memory.buffer).getBigInt64(block, true)}`);

  // budget runs out mid-loop: the compiled code records the trap in the run block and returns.
  dv.setBigInt64(block, 10n, true);
  const trapped = core.call_compiled(base, p, n);
  const d2 = new DataView(core.memory.buffer);
  out.push(`budget 10: returned ${trapped}, trap kind ${d2.getInt32(block + 8, true)}, site ${d2.getInt32(block + 12, true)}, no exception`);

  // the core grows memory after instantiation; the compiled code still sees it.
  const pages = core.grow(64);
  new DataView(core.memory.buffer).setBigInt64(block, 1_000_000n, true);
  const after = core.call_compiled(base, p, n);
  out.push(`after core grew memory to ${pages} pages: same answer ${after === got}`);

  // timing: core -> compiled call overhead, compiled -> core import call, inline
  const reps = 20000;
  const time = (slot) => { core.call_compiled_many(slot, p, n, 200); const a = performance.now(); core.call_compiled_many(slot, p, n, reps); return ((performance.now() - a) * 1e6) / (reps * n); };
  out.push(`ns per item: inline add ${time(base + 2).toFixed(2)}, via imported core_add ${time(base + 1).toFixed(2)}`);
  const callNs = (() => { const a = performance.now(); core.call_compiled_many(base + 2, p, 0, 1_000_000); return ((performance.now() - a) * 1e6) / 1e6; })();
  out.push(`ns per core -> compiled call_indirect (empty list): ${callNs.toFixed(2)}`);
  return out;
}

if (isMainThread) {
  for (const l of run("main thread")) console.log(l);
  const w = new Worker(new URL(import.meta.url), { workerData: {} });
  w.on("message", (lines) => { for (const l of lines) console.log("[worker] " + l); });
  w.on("error", (e) => console.log("[worker] error " + e));
} else {
  parentPort.postMessage(run("worker"));
}
