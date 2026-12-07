// Self time from a V8 .cpuprofile (node --cpu-prof), grouped by where it runs: the generated module
// (named by the encoder's name section: `parseExpr#12`; an older module's are `wasm-function[N]`), the primitive bridge (codec, the backend's memory
// access, the layout recomputed per call, Rust's allocator, bench-rt's primitive), the math imports, the front end and
// compiler, and the rest; then the top functions. A sample in a bridge group (the allocator, layouts,
// bench-rt) whose nearest named caller is the front end or the compiler is counted there instead:
// the compile allocates and lays out too. See README.md.
//
//   node scripts/peg-profile/cpuprof-groups.mjs <file.cpuprofile> [top N]

import { readFileSync } from "node:fs";

const p = JSON.parse(readFileSync(process.argv[2], "utf8"));
const TOP = Number(process.argv[3] ?? 12);
const byId = new Map(p.nodes.map((n) => [n.id, n]));
const groups = [
  ["generated module", (f, url) => /^wasm-function\[/.test(f) || /^wasm:\/\/wasm\/[0-9a-f]+$/.test(url)],
  ["bridge: layout recomputed per call", (f) => /bench_lir6layout/.test(f) || /BTreeMap.*Layout/.test(f)],
  ["bridge: codec and memory access", (f) => /bench_lir5codec|Backend4load|Backend5store|Backend10read_bytes|Backend11write_bytes|^rt_prim$|bench_lir6bridge/.test(f)],
  ["bridge: Rust allocator", (f) => /dlmalloc|rust_realloc|rust_alloc|rust_dealloc|drop_glue|drop_slow/.test(f)],
  ["bridge: bench-rt primitive", (f) => /bench_rt/.test(f)],
  // The math imports (`sin`, `exp`) run in the core's bench-math, called straight from the module.
  ["import: bench-math", (f) => /bench_math/.test(f)],
  ["front end, lowering, encoding", (f) => /bench_syntax|bench_check|bench_ir|bench_wasm|wb_base|wb_commands|sha256/.test(f)],
];
const parent = new Map();
for (const n of p.nodes) for (const c of n.children ?? []) parent.set(c, n.id);
const BRIDGE = /^rt_prim$|bench_lir6bridge/;
const COMPILE = /bench_syntax|bench_check|bench_ir|bench_wasm|bench_lir5lower|bench_lir4pass|bench_lir6prelude/;
// The nearest caller that is the bridge or the compile, or none.
const caller = (id) => {
  for (let cur = parent.get(id); cur !== undefined; cur = parent.get(cur)) {
    const f = byId.get(cur).callFrame.functionName;
    if (BRIDGE.test(f)) return "bridge";
    if (COMPILE.test(f)) return "compile";
  }
  return null;
};
const group = new Map();
const fn = new Map();
const dt = p.timeDeltas;
for (let i = 0; i < p.samples.length; i++) {
  const frame = byId.get(p.samples[i]).callFrame;
  const f = frame.functionName || "(anonymous)";
  let g = (groups.find(([, t]) => t(f, frame.url)) ?? ["other (idle, GC, JS)"])[0];
  if (g.startsWith("bridge:") && caller(p.samples[i]) === "compile") g = "front end, lowering, encoding";
  group.set(g, (group.get(g) ?? 0) + (dt[i] ?? 0));
  fn.set(f, (fn.get(f) ?? 0) + (dt[i] ?? 0));
}
const total = [...group.values()].reduce((a, b) => a + b, 0);
const pct = (v) => `${((100 * v) / total).toFixed(1).padStart(5)}%`;
for (const [k, v] of [...group].sort((a, b) => b[1] - a[1])) console.log(`${pct(v)}  ${k}`);
console.log("top functions:");
for (const [k, v] of [...fn].sort((a, b) => b[1] - a[1]).slice(0, TOP)) console.log(`${pct(v)}  ${k.slice(0, 140)}`);
