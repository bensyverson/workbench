// Times hot Bench code through the Rust core's two interpreters (`wb bench run --engine tree|ir`)
// against the same computation in plain JavaScript. See README.md.
//
//   node scripts/interp-speed/time.mjs [--samples N] [--only fm|spot|raw] [--wb <path>] [--wasm <path>]

import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { aimedRay, atPlane, traceRay } from "../../examples/gallery/lens-bench/lensbench/optics/trace.js";
import { voice } from "./fm.js";
import { coreImports } from "../../web/compiled.js";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");

const args = process.argv.slice(2);
const flag = (name, dflt) => {
  const i = args.indexOf(name);
  return i < 0 ? dflt : args[i + 1];
};
const SAMPLES = Number(flag("--samples", "5"));
const ONLY = flag("--only", null);
const WB = flag("--wb", join(root, "target/release/wb"));
const WASM = flag("--wasm", join(root, "target/interp-speed/wasm32-unknown-unknown/release/interp_speed_wasm_runner.wasm"));

// ---- the workloads ----

const golden = JSON.parse(readFileSync(join(root, "crates/bench-eval/tests/golden/ports-optics.json"), "utf8"));
const SYSTEM = golden.systems["double-gauss@1000000"];
const Z_IMG = 158.36869292339668; // the golden's zImg for that system
const THETA = 0.15;

/** The JavaScript originals (Lens Bench's trace.js), driven by the same loops as optics-driver.bench. */
function spotWorkJs(sys, n, theta, zImg) {
  const t = { sum: 0, rays: 0, landed: 0 };
  const cfg = { dist: 0, theta, height: 0 };
  for (let w = 0; w < 3; w++) {
    for (let i = 0; i < n; i++) {
      for (let j = 0; j < n; j++) {
        const px = -1 + (2 * i) / (n - 1);
        const py = -1 + (2 * j) / (n - 1);
        if (px * px + py * py <= 1) {
          t.rays += 1;
          const r = aimedRay(sys, w, cfg, px, py);
          if (r !== null && r.ok && !r.blocked) {
            const [x, y] = atPlane(r, zImg);
            t.sum += x + y;
            t.landed += 1;
          }
        }
      }
    }
  }
  return t;
}

function rawWorkJs(sys, m, theta, zImg) {
  const t = { sum: 0, rays: 0, landed: 0 };
  const semi = sys.surf[0].semi;
  const dy = -Math.sin(theta);
  const dz = Math.cos(theta);
  for (let w = 0; w < 3; w++) {
    for (let i = 0; i < m; i++) {
      const y = -semi + (2 * semi * i) / (m - 1);
      t.rays += 1;
      const r = traceRay(sys, w, { x: 0, y, z: -12, dx: 0, dy, dz });
      if (r.ok && !r.blocked) {
        const [x, yy] = atPlane(r, zImg);
        t.sum += x + yy;
        t.landed += 1;
      }
    }
  }
  return t;
}

/**
 * Each workload: a Bench file and function, its JSON arguments at a size, the JS twin, the unit
 * the time is divided by, and a small and a large size (the small run's time is subtracted, so
 * process start, parse, check and lowering drop out).
 */
const WORKLOADS = {
  fm: {
    file: () => join(here, "fm.bench"),
    fn: "voice",
    args: (s) => [220.0, s, 44100.0],
    js: (s) => voice(220, s, 44100),
    units: (r) => r.count,
    unit: "sample",
    small: 0.01,
    large: 2.0,
  },
  spot: {
    file: () => opticsFile(),
    fn: "spotWork",
    args: (n) => [SYSTEM, n, THETA, Z_IMG],
    js: (n) => spotWorkJs(SYSTEM, n, THETA, Z_IMG),
    units: (r) => r.rays,
    unit: "aimed ray",
    small: 3,
    large: 40,
  },
  raw: {
    file: () => opticsFile(),
    fn: "rawWork",
    args: (m) => [SYSTEM, m, THETA, Z_IMG],
    js: (m) => rawWorkJs(SYSTEM, m, THETA, Z_IMG),
    units: (r) => r.rays,
    unit: "raw ray",
    small: 10,
    large: 20000,
  },
};

let opticsPath = null;
/** The optics port with the driver appended, in a temp folder. */
function opticsFile() {
  if (opticsPath) return opticsPath;
  const dir = mkdtempSync(join(tmpdir(), "interp-speed-"));
  opticsPath = join(dir, "optics-timed.bench");
  const port = readFileSync(join(root, "crates/bench-eval/tests/ports/optics.bench"), "utf8");
  writeFileSync(opticsPath, port + readFileSync(join(here, "optics-driver.bench"), "utf8"));
  return opticsPath;
}

// ---- timing ----

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};

/** One `wb bench run`: wall milliseconds and the parsed result. */
function wbRun(w, engine, size) {
  const argv = ["bench", "run", w.file(), w.fn, JSON.stringify(w.args(size)), "--engine", engine,
    "--steps", "100000000000", "--cells", "100000000000"];
  const t0 = process.hrtime.bigint();
  const r = spawnSync(WB, argv, { encoding: "utf8", maxBuffer: 1 << 26 });
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  if (r.status !== 0) throw new Error(`wb ${argv.slice(0, 4).join(" ")} … --engine ${engine}: exit ${r.status}\n${r.stderr}`);
  return { ms, result: JSON.parse(r.stdout) };
}

let wasm = null;
/** The same command inside wasm (wasm-runner/), in this process: wall milliseconds and the result. */
function wasmRun(w, engine, size) {
  if (!wasm) {
    const box = {};
    box.x = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(WASM)), coreImports(() => box.x)).exports;
    wasm = box.x;
  }
  const argv = ["bench", "run", "file.bench", w.fn, JSON.stringify(w.args(size)), "--engine", engine,
    "--steps", "100000000000", "--cells", "100000000000"];
  const req = new TextEncoder().encode([...argv, readFileSync(w.file(), "utf8")].join("\0"));
  const p = wasm.alloc(req.length);
  new Uint8Array(wasm.memory.buffer, p, req.length).set(req);
  const t0 = process.hrtime.bigint();
  const n = Number(wasm.run(p, req.length));
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.out_ptr(), Math.abs(n)));
  if (n < 0) throw new Error(`wasm ${w.fn} --engine ${engine}: ${text}`);
  return { ms, result: JSON.parse(text) };
}

function timeBench(w, engine, runner = wbRun) {
  const small = [];
  const large = [];
  let rs;
  let rl;
  for (let i = 0; i < SAMPLES; i++) {
    const a = runner(w, engine, w.small);
    const b = runner(w, engine, w.large);
    small.push(a.ms);
    large.push(b.ms);
    rs = a.result;
    rl = b.result;
  }
  const units = w.units(rl) - w.units(rs);
  return { perUnitNs: ((median(large) - median(small)) * 1e6) / units, fixedMs: median(small), result: rl, spread: spreadOf(large) };
}

function timeJs(w) {
  const t0 = process.hrtime.bigint();
  const first = w.js(w.large);
  const coldMs = Number(process.hrtime.bigint() - t0) / 1e6;
  const runs = [];
  let result = first;
  for (let i = 0; i < Math.max(SAMPLES, 7); i++) {
    const a = process.hrtime.bigint();
    result = w.js(w.large);
    runs.push(Number(process.hrtime.bigint() - a) / 1e6);
  }
  const units = w.units(result);
  return { perUnitNs: (median(runs) * 1e6) / units, coldNs: (coldMs * 1e6) / units, result, spread: spreadOf(runs) };
}

/** The interquartile range as a fraction of the median. */
function spreadOf(xs) {
  const s = [...xs].sort((a, b) => a - b);
  const q = (p) => s[Math.min(s.length - 1, Math.floor(p * (s.length - 1)))];
  return (q(0.75) - q(0.25)) / median(s);
}

const fmt = (ns) => (ns >= 1000 ? `${(ns / 1000).toFixed(2)} µs` : `${ns.toFixed(1)} ns`);
const pct = (x) => `${(x * 100).toFixed(0)}%`;

for (const [name, w] of Object.entries(WORKLOADS)) {
  if (ONLY && ONLY !== name) continue;
  const js = timeJs(w);
  const tree = timeBench(w, "tree");
  const ir = timeBench(w, "ir");
  const hasWasm = existsSync(WASM);
  const wtree = hasWasm ? timeBench(w, "tree", wasmRun) : null;
  const wir = hasWasm ? timeBench(w, "ir", wasmRun) : null;
  console.log(`\n${name}: one ${w.unit}, large size ${w.large}, small ${w.small}, ${SAMPLES} samples each`);
  console.log(`  JS warm   ${fmt(js.perUnitNs).padStart(10)}   (cold first call ${fmt(js.coldNs)}, spread ${pct(js.spread)})`);
  console.log(`  tree      ${fmt(tree.perUnitNs).padStart(10)}   ${(tree.perUnitNs / js.perUnitNs).toFixed(1)}x JS   (fixed ${tree.fixedMs.toFixed(1)} ms, spread ${pct(tree.spread)})`);
  console.log(`  ir        ${fmt(ir.perUnitNs).padStart(10)}   ${(ir.perUnitNs / js.perUnitNs).toFixed(1)}x JS   (fixed ${ir.fixedMs.toFixed(1)} ms, spread ${pct(ir.spread)})`);
  for (const [label, r] of [["wasm tree", wtree], ["wasm ir", wir]]) {
    if (r) console.log(`  ${label.padEnd(9)} ${fmt(r.perUnitNs).padStart(10)}   ${(r.perUnitNs / js.perUnitNs).toFixed(1)}x JS   (fixed ${r.fixedMs.toFixed(1)} ms, spread ${pct(r.spread)})`);
  }
  if (!hasWasm) console.log(`  (no wasm rows: build ${WASM}, see README.md)`);
  console.log(`  results   JS ${JSON.stringify(js.result)}`);
  console.log(`            tree ${JSON.stringify(tree.result)}`);
  console.log(`            ir   ${JSON.stringify(ir.result)}`);
  if (wtree) console.log(`            wasm ${JSON.stringify(wtree.result)} ${JSON.stringify(wir.result)}`);
}
