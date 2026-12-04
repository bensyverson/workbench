// Timing. `node bench.mjs` runs the driver: for each scenario it spawns a fresh node per engine, 7 times (cold = the first
// batch of a fresh process; warm = median of the next runs in the same process), and prints a table of medians.
// `node bench.mjs <js|wasm> <scenario-index> [warmRuns]` is one child: it prints one JSON line.
import { spawnSync } from "node:child_process";
import { scene, makeJob, runJs } from "./job.mjs";
import { load } from "./shim.mjs";

const WIDE = [0, 0.3, 0.6, 0.9, 1.2, 1.5, 1.8];
const SCENES = [
  ["infinity f/2", 1e6, undefined, 2],
  ["finite-500mm f/2", 500, undefined, 2],
  ["infinity f/1.2 wide", 1e6, WIDE, 1.2],
];
const K = 40;
const median = (a) => [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)];
const ms = () => Number(process.hrtime.bigint()) / 1e6;
const time = (f) => { const t = ms(); f(); return ms() - t; };

function child(engine, si, warmRuns) {
  const [label, objdist, fr, fn] = SCENES[si];
  const sc = scene("double-gauss", objdist, fr, fn);
  const job = makeJob(sc, K);
  const n = job.rays.length;
  const res = { engine, label, rays: n };
  if (engine === "js") {
    res.cold = time(() => runJs(sc.sys, job.rays));
    const w = [];
    for (let i = 0; i < warmRuns; i++) w.push(time(() => runJs(sc.sys, job.rays)));
    res.warm = median(w);
  } else {
    let wasm;
    res.instantiate = time(() => { wasm = load(); });
    res.cold = time(() => wasm.batch(job.words, n));
    const w = [];
    for (let i = 0; i < warmRuns; i++) w.push(time(() => wasm.batch(job.words, n)));
    res.warm = median(w);
    const p = wasm.prepare(job.words, n);
    const c = [];
    for (let i = 0; i < warmRuns; i++) c.push(time(() => p.run()));
    res.warmComputeOnly = median(c);
    const one = p.one(job.headWords, job.nsurf);
    const o = [];
    for (let i = 0; i < 7; i++) o.push(time(() => { for (let k = 0; k < n; k++) one(k); }));
    res.warmPerRayCalls = median(o);
  }
  console.log(JSON.stringify(res));
}

if (process.argv[2]) {
  child(process.argv[2], Number(process.argv[3]), Number(process.argv[4] ?? 15));
} else {
  const rows = [];
  for (let si = 0; si < SCENES.length; si++) {
    for (const engine of ["js", "wasm"]) {
      const runs = [];
      for (let i = 0; i < 7; i++) {
        const r = spawnSync(process.execPath, [new URL(import.meta.url).pathname, engine, String(si)], { encoding: "utf8" });
        runs.push(JSON.parse(r.stdout));
      }
      const pick = (k) => (runs[0][k] === undefined ? undefined : median(runs.map((r) => r[k])));
      rows.push({ scene: SCENES[si][0], engine, rays: runs[0].rays, cold: pick("cold"), warm: pick("warm"), instantiate: pick("instantiate"), computeOnly: pick("warmComputeOnly"), perRay: pick("warmPerRayCalls") });
    }
  }
  const f = (v) => (v === undefined ? "-" : v.toFixed(1));
  console.log("scene | engine | rays | cold ms | warm ms | instantiate ms | warm compute-only ms | warm per-ray-call ms");
  for (const r of rows) console.log(`${r.scene} | ${r.engine} | ${r.rays} | ${f(r.cold)} | ${f(r.warm)} | ${f(r.instantiate)} | ${f(r.computeOnly)} | ${f(r.perRay)}`);
}
