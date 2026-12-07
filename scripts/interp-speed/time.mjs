// Times hot Bench code through the Rust core's two interpreters (`wb bench run --engine tree|ir`)
// against the same computation in plain JavaScript. See README.md.
//
//   node scripts/interp-speed/time.mjs [--samples N] [--only fm|spot|raw|peg] [--depth N] [--wb <path>] [--wasm <path>] [--skip-interp] [--strip] [--liftoff]
//
// The compiled rows are timed in V8's steady state (--no-liftoff) unless --liftoff; wasm-mode.mjs says why.

import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { aimedRay, atPlane, traceRay } from "../../examples/gallery/lens-bench/lensbench/optics/trace.js";
import { voice } from "./fm.js";
import { runParse } from "../../examples/gallery/playground/langplay/peg-run.js";
import { coreImports } from "../../web/compiled.js";
import { wasmMode } from "./wasm-mode.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");

const args = process.argv.slice(2);
const MODE = wasmMode(args); // before the runner compiles; takes --liftoff out of args
const flag = (name, dflt) => {
  const i = args.indexOf(name);
  return i < 0 ? dflt : args[i + 1];
};
const SAMPLES = Number(flag("--samples", "5"));
const ONLY = flag("--only", null);
const SKIP_INTERP = args.includes("--skip-interp"); // time only JS and the compiled rows
const DEPTH = flag("--depth", null); // a depth budget for every Bench row (the default is the host's 372)
const STRIP = args.includes("--strip"); // also the compiled rows without checks, without charges, without both, interleaved over the rounds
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

// The PEG workload: the calculator grammar of the port's goldens, parsed over a generated program.
const pegGolden = JSON.parse(readFileSync(join(root, "crates/bench-eval/tests/golden/ports-peg.json"), "utf8"));
const PEG_GRAMMAR_GOLDEN = pegGolden.find((c) => c.grammar === "calc").g; // the original's shape: a union case is {case: ...}, rules an object

/** The same grammar in bench-rt's JSON form (docs: bench-rt/src/json.rs): a map as pairs, a case as {<name>: {<fields>}}, a case without fields as its name. */
function pegGrammarBench(g) {
  const ex = (e) => {
    const { case: name, ...fields } = e;
    for (const k of ["e", "a"]) if (k in fields) fields[k] = Array.isArray(fields[k]) ? fields[k].map(ex) : ex(fields[k]);
    return Object.keys(fields).length ? { [name]: fields } : name;
  };
  return { start: g.start, rules: Object.entries(g.rules).map(([n, r]) => [n, { line: r.line, e: ex(r.e) }]) };
}
const PEG_GRAMMAR = pegGrammarBench(PEG_GRAMMAR_GOLDEN);

/** The same grammar in peg-run.js's form: rules in a Map, kinds in `k`, class bounds as one-character strings. */
function pegGrammarJs(g) {
  const ex = (e) => {
    switch (e.case) {
      case "lit": return { k: "lit", s: e.s };
      case "cls": return { k: "cls", r: e.r.map(([a, b]) => [String.fromCodePoint(a), String.fromCodePoint(b)]), neg: e.neg, src: e.src };
      case "any": return { k: "any" };
      case "ref": return { k: "ref", n: e.n };
      case "seq": case "alt": return { k: e.case, a: e.a.map(ex) };
      case "rep": return { k: "rep", e: ex(e.e), min: e.min, max: e.max === null ? Infinity : e.max };
      case "and": case "not": return { k: e.case, e: ex(e.e) };
      default: throw new Error(`peg grammar: unknown case ${e.case}`);
    }
  };
  return { start: g.start, rules: new Map(Object.entries(g.rules).map(([n, r]) => [n, { line: r.line, body: ex(r.e) }])) };
}
const PEG_GRAMMAR_JS = pegGrammarJs(PEG_GRAMMAR_GOLDEN);

/** A program of n statements, deterministic: `let` and `fn` lines alternate. */
const pegText = (n) =>
  Array.from({ length: n }, (_, i) => (i % 2 === 0 ? `let a${i} = ${i} + 2 * 3` : `fn f${i}(x, y) = x ^ 2 + y * ${i}`)).join("\n");

const nodeCountJs = (n) => n.k.reduce((c, k) => c + nodeCountJs(k), 1);
function pegWorkJs(n) {
  const r = runParse(PEG_GRAMMAR_JS, pegText(n));
  return { stmts: n, nodes: r.parsed ? nodeCountJs(r.tree) : -1, steps: r.parsed ? r.steps : 0, memoHits: r.parsed ? r.memoHits : 0 };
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
  peg: {
    file: () => pegFile(),
    fn: "pegWork",
    args: (n) => [PEG_GRAMMAR, pegText(n), n],
    js: (n) => pegWorkJs(n),
    units: (r) => r.stmts,
    unit: "statement parsed",
    small: 20,
    large: 400,
    mayFallBack: true, // the port does not compile yet (maps): the compiled row says why instead of failing
  },
};

const portPaths = {};
/** A port with its timing driver appended, in a temp folder. */
function portWithDriver(name, driver) {
  if (portPaths[name]) return portPaths[name];
  const dir = mkdtempSync(join(tmpdir(), "interp-speed-"));
  const path = join(dir, `${name}-timed.bench`);
  const port = readFileSync(join(root, `crates/bench-eval/tests/ports/${name}.bench`), "utf8");
  writeFileSync(path, port + readFileSync(join(here, driver), "utf8"));
  return (portPaths[name] = path);
}
const opticsFile = () => portWithDriver("optics", "optics-driver.bench");
const pegFile = () => portWithDriver("peg", "peg-driver.bench");

/** A compiled run that fell back to the IR interpreter; its message carries the runner's note. */
class FellBack extends Error {}

// ---- timing ----

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2] : (s[s.length / 2 - 1] + s[s.length / 2]) / 2;
};

/** One `wb bench run`: wall milliseconds and the parsed result. */
function wbRun(w, engine, size) {
  const argv = ["bench", "run", w.file(), w.fn, JSON.stringify(w.args(size)), "--engine", engine,
    "--steps", "100000000000", "--cells", "100000000000", ...(DEPTH ? ["--depth", DEPTH] : [])];
  const t0 = process.hrtime.bigint();
  const r = spawnSync(WB, argv, { encoding: "utf8", maxBuffer: 1 << 26 });
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  if (r.status !== 0) throw new Error(`wb ${argv.slice(0, 4).join(" ")} … --engine ${engine}: exit ${r.status}\n${r.stderr}`);
  return { ms, result: JSON.parse(r.stdout) };
}

let wasm = null;
/** The runner's instance, made once. */
function loadWasm() {
  if (!wasm) {
    const box = {};
    box.x = new WebAssembly.Instance(new WebAssembly.Module(readFileSync(WASM)), coreImports(() => box.x)).exports;
    wasm = box.x;
  }
  return wasm;
}
/** The same command inside wasm (wasm-runner/), in this process: wall milliseconds and the result. */
function wasmRun(w, engine, size) {
  loadWasm();
  const argv = ["bench", "run", "file.bench", w.fn, JSON.stringify(w.args(size)), "--engine", engine,
    "--steps", "100000000000", "--cells", "100000000000", ...(DEPTH ? ["--depth", DEPTH] : [])];
  const req = new TextEncoder().encode([...argv, readFileSync(w.file(), "utf8")].join("\0"));
  const p = wasm.alloc(req.length);
  new Uint8Array(wasm.memory.buffer, p, req.length).set(req);
  const t0 = process.hrtime.bigint();
  const n = Number(wasm.run(p, req.length));
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  const text = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.out_ptr(), Math.abs(n)));
  if (n < 0) throw new Error(`wasm ${w.fn} --engine ${engine}: ${text}`);
  const note = new TextDecoder().decode(new Uint8Array(wasm.memory.buffer, wasm.note_ptr(), wasm.note_len()));
  // A compiled row that fell back would time the IR interpreter under the compiled label.
  if (engine === "wasm" && note) throw new FellBack(note.trim());
  return { ms, result: JSON.parse(text) };
}

/** One small and one large run. */
function samplePair(w, engine, runner) {
  return { a: runner(w, engine, w.small), b: runner(w, engine, w.large) };
}

/** The per-unit time from the pairs sampled for one row. */
function summarize(w, pairs) {
  const small = pairs.map((p) => p.a.ms);
  const large = pairs.map((p) => p.b.ms);
  const rs = pairs[pairs.length - 1].a.result;
  const rl = pairs[pairs.length - 1].b.result;
  const units = w.units(rl) - w.units(rs);
  return { perUnitNs: ((median(large) - median(small)) * 1e6) / units, fixedMs: median(small), result: rl, spread: spreadOf(large), large };
}

function timeBench(w, engine, runner = wbRun) {
  const pairs = [];
  for (let i = 0; i < SAMPLES; i++) pairs.push(samplePair(w, engine, runner));
  return summarize(w, pairs);
}

/**
 * The compiled row under several strip settings, one round at a time: each round samples every
 * setting once, starting one setting later than the round before, so no setting always runs first
 * (the first row used to time the runner while it still tiered up).
 * @param {[string, number][]} settings label and `bench_wasm::Strip` bits
 */
function timeStripInterleaved(w, settings) {
  const pairs = settings.map(() => []);
  for (let round = 0; round < SAMPLES; round++) {
    for (let k = 0; k < settings.length; k++) {
      const idx = (round + k) % settings.length;
      wasmStrip(settings[idx][1]);
      pairs[idx].push(samplePair(w, "wasm", wasmRun));
    }
  }
  wasmStrip(0);
  return settings.map(([label], i) => [label, summarize(w, pairs[i])]);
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

/** Leaves checked arithmetic (bit 0) and the budget's charges (bit 1) out of the compiled modules made from now on. */
function wasmStrip(bits) {
  loadWasm().set_strip(bits);
}

/** Equal as JSON, whatever the order of the object keys (Bench sorts them; the JS twin does not). */
const canon = (x) => JSON.stringify(x, (_, v) => (v && typeof v === "object" && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1))) : v));
const same = (a, b) => canon(a) === canon(b);

for (const [name, w] of Object.entries(WORKLOADS)) {
  if (ONLY && ONLY !== name) continue;
  const js = timeJs(w);
  const hasWasm = existsSync(WASM);
  const tree = SKIP_INTERP ? null : timeBench(w, "tree");
  const ir = SKIP_INTERP ? null : timeBench(w, "ir");
  const wtree = hasWasm && !SKIP_INTERP ? timeBench(w, "tree", wasmRun) : null;
  const wir = hasWasm && !SKIP_INTERP ? timeBench(w, "ir", wasmRun) : null;
  let compiled = null;
  let interpreted = null; // the note of a compiled run that fell back (workloads with mayFallBack)
  if (hasWasm) {
    try {
      compiled = timeBench(w, "wasm", wasmRun);
    } catch (e) {
      if (!(w.mayFallBack && e instanceof FellBack)) throw e;
      interpreted = e.message;
    }
  }
  /** The same compiled run with the checks, the charges or both left out (bench_wasm::Strip), same process, the four settings interleaved over the rounds. */
  let stripped = [];
  let strippedBase = null; // the unstripped setting, sampled in the same rounds
  if (hasWasm && STRIP && compiled) {
    const all = timeStripInterleaved(w, [["unstripped", 0], ["no checks", 1], ["no charges", 2], ["neither", 3]]);
    strippedBase = all[0][1];
    stripped = all.slice(1);
  }
  const row = (label, r) =>
    `  ${label.padEnd(15)} ${fmt(r.perUnitNs).padStart(10)}   ${(r.perUnitNs / js.perUnitNs).toFixed(2)}x JS   (fixed ${r.fixedMs.toFixed(1)} ms, spread ${pct(r.spread)})`;
  console.log(`\n${name}: one ${w.unit}, large size ${w.large}, small ${w.small}, ${SAMPLES} samples each, compiled rows ${MODE}`);
  console.log(`  JS warm         ${fmt(js.perUnitNs).padStart(10)}   (cold first call ${fmt(js.coldNs)}, spread ${pct(js.spread)})`);
  if (tree) console.log(row("tree", tree));
  if (ir) console.log(row("ir", ir));
  if (wtree) console.log(row("wasm tree", wtree));
  if (wir) console.log(row("wasm ir", wir));
  if (compiled) console.log(row("wasm compiled", compiled));
  if (interpreted) console.log(`  wasm compiled   interpreted: ${interpreted}`);
  if (strippedBase) console.log(row("  unstripped", strippedBase));
  for (const [label, r] of stripped) console.log(row(`  ${label}`, r));
  if (strippedBase) for (const [label, r] of [["unstripped", strippedBase], ...stripped]) console.log(`  rounds ${label.padEnd(10)} large ms ${r.large.map((x) => x.toFixed(1)).join(" ")}`);
  if (!hasWasm) console.log(`  (no wasm rows: build ${WASM}, see README.md)`);
  console.log(`  results   JS ${JSON.stringify(js.result)}`);
  if (tree) console.log(`            tree ${JSON.stringify(tree.result)}`);
  if (ir) console.log(`            ir   ${JSON.stringify(ir.result)}`);
  if (wtree) console.log(`            wasm ${JSON.stringify(wtree.result)} ${JSON.stringify(wir.result)}`);
  if (compiled) {
    console.log(`            compiled ${JSON.stringify(compiled.result)}`);
    for (const [label, r] of stripped) console.log(`            ${label} ${JSON.stringify(r.result)}`);
    if (tree && !same(tree.result, compiled.result)) console.log("  !! the compiled result differs from the tree walker's");
  }
  // The PEG results are integers, so every engine must agree with the JS original exactly.
  if (name === "peg") for (const [label, r] of [["tree", tree], ["ir", ir], ["wasm tree", wtree], ["wasm ir", wir], ["compiled", compiled]]) if (r && !same(js.result, r.result)) console.log(`  !! the ${label} result differs from JS`);
}
