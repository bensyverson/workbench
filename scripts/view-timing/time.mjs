// Times the view functions of the two example workbenches, interpreted and compiled, with the
// same answer from every engine checked first (equivalence.mjs). See README.md.
//
//   node scripts/view-timing/time.mjs [--runs 7] [--only <substr>] [--json <file>]
//
// Every target is a command line run fresh (a new process each time), stdout to the null device,
// bounded by `timeout 600`. Each number is the wall time of one whole `wb` invocation: process
// start, parse, check, lowering and the run itself, so the per-target rows split out the parts
// they can (start, check, lower) and the slope targets divide the difference of medians at two
// sizes, which drops every part that does not grow with the size. `uptime`'s 1-minute load prints
// beside each row: other agents build on this machine.
//
// The C engine's compiled binary is cached by hash (crates/bench-child/README.md), so the `c`
// rows reuse one build; `--cold <target substr>` runs one target once with an empty cache
// directory, which is the C build's compile time.
// @ts-nocheck
import { spawnSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { loadavg } from "node:os";
import { fileURLToPath } from "node:url";

const arg = (name, dflt) => {
  const i = process.argv.indexOf(name);
  return i < 0 ? dflt : process.argv[i + 1];
};
const RUNS = Number(arg("--runs", "7"));
const ONLY = arg("--only", "");
const JSON_OUT = arg("--json", "");
const ROOT = fileURLToPath(new URL("../../", import.meta.url));
const WB = ROOT + "target/release/wb";
const RX = "scripts/view-timing/reaction/measure.bench";
const DD = "scripts/view-timing/datadesk/measure.bench";
const CACHE = ROOT + "target/view-timing/c-cache";
const NULL = "/dev/null";

const load = () => Number(loadavg()[0].toFixed(2));

/** One timed run of a command line. Throws on a non-zero exit: a trap is not a time. */
function once(args, env) {
  const t0 = process.hrtime.bigint();
  const r = spawnSync("timeout", ["600", WB, ...args], { cwd: ROOT, env: { ...process.env, ...env }, stdio: ["ignore", "pipe", "pipe"], maxBuffer: 1 << 28 });
  const ms = Number(process.hrtime.bigint() - t0) / 1e6;
  if (r.status !== 0) {
    throw new Error(`exit ${r.status}: ${r.stderr.toString().slice(0, 300)}`);
  }
  if (r.stderr.length > 0 && r.stderr.toString().includes("note:")) {
    throw new Error(`fell back to an interpreter: ${r.stderr.toString().slice(0, 300)}`);
  }
  return ms;
}

const median = (xs) => xs.slice().sort((a, b) => a - b)[Math.floor(xs.length / 2)];

/** Runs a target RUNS times and reports median (min, max), with the load before and after. */
function measure(label, args, opts = {}) {
  const env = opts.cache ? { WB_C_CACHE: opts.cache } : {};
  const before = load();
  const times = [];
  for (let i = 0; i < RUNS; i++) times.push(once(args, env));
  const after = load();
  const row = { label, cmd: ["timeout", "600", "target/release/wb", ...args].join(" "), median: median(times), min: Math.min(...times), max: Math.max(...times), load: [before, after] };
  console.log(
    `${label.padEnd(34)} median ${row.median.toFixed(1).padStart(8)} ms  (min ${row.min.toFixed(1)}, max ${row.max.toFixed(1)})  load ${before} -> ${after}`,
  );
  return row;
}

const rows = [];
const run = (label, args, opts) => rows.push(measure(label, args, opts));
const maybe = (label, args, opts) => {
  if (!ONLY || label.includes(ONLY)) run(label, args, opts);
};

rmSync(CACHE, { recursive: true, force: true });
mkdirSync(CACHE, { recursive: true });
const warm = { cache: CACHE };

// ---- parts that are not the run: process start, parse and check, lowering ----
maybe("rx.start(wb help)", ["help"]);
maybe("rx.check", ["bench", "check", RX]);
maybe("rx.lower(colorWork)", ["bench", "ir", RX, "colorWork"]);
maybe("dd.check", ["bench", "check", DD]);
maybe("dd.lower(deskNodes)", ["bench", "ir", DD, "deskNodes"]);

// ---- reaction: the view, and the per-pixel coloring ----
for (const e of ["tree", "c"]) maybe(`rx.noop.${e}`, ["bench", "run", RX, "noop", "--engine", e], warm);
maybe("rx.view(ui:culture, interp)", ["bench", "run", RX, "ui:culture", "fixtureState", "dish", "fixtureView"], warm);
for (const e of ["tree", "ir", "lir", "wasm", "c"]) maybe(`rx.colorWork.${e}`, ["bench", "run", RX, "colorWork", "--engine", e], warm);
for (const e of ["tree", "ir", "lir", "wasm", "c"]) maybe(`rx.cultureWork.${e}`, ["bench", "run", RX, "cultureWorkCall", "--engine", e], warm);
// Calibration: the same loop at 1x, 4x and 16x the cells, with the picture kept as a checksum
// (colorSum) so the answer's bytes stay out of the run, and returned whole (colorN).
for (const e of ["tree", "wasm", "c"])
  for (const n of [16384, 65536, 262144]) maybe(`rx.colorN(${n}).${e}`, ["bench", "run", RX, "colorN", `[${n}]`, "--engine", e], warm);
for (const e of ["tree", "wasm", "c"])
  for (const n of [16384, 65536, 262144]) maybe(`rx.colorSum(${n}).${e}`, ["bench", "run", RX, "colorSum", `[${n}]`, "--engine", e], warm);

// ---- data desk: the dashboard view, its pipeline, its node tree ----
for (const e of ["tree", "ir", "lir", "wasm", "c"]) maybe(`dd.noop.${e}`, ["bench", "run", DD, "noop", "--engine", e], warm);
maybe("dd.view(ui:charts, interp)", ["bench", "run", DD, "ui:charts", "fixtureState", "roastery", "fixtureView"], warm);
for (const e of ["tree", "ir", "lir", "wasm", "c"]) maybe(`dd.deskCompute.${e}`, ["bench", "run", DD, "deskCompute", "--engine", e], warm);
for (const e of ["tree", "ir", "lir", "c"]) maybe(`dd.deskNodes.${e}`, ["bench", "run", DD, "deskNodes", "--engine", e], warm);
maybe("dd.deskNodes.wasm", ["bench", "run", DD, "deskNodes", "--engine", "wasm", "--depth", "100"], warm);
// Calibration: the pipeline at 1x, 2x, 4x and 8x the order rows (100 is about a quarter of 425).
for (const e of ["tree", "c"])
  for (const n of [50, 100, 200, 400]) maybe(`dd.deskComputeN(${n}).${e}`, ["bench", "run", DD, "deskComputeN", `[${n}]`, "--engine", e], warm);

// ---- the C build's compile time: one run with an empty cache ----
const coldSubstr = arg("--cold", "");
if (coldSubstr) {
  const coldCache = CACHE + "-cold";
  rmSync(coldCache, { recursive: true, force: true });
  mkdirSync(coldCache, { recursive: true });
  const targets = [
    ["rx.colorWork.c(cold)", ["bench", "run", RX, "colorWork", "--engine", "c"]],
    ["dd.deskNodes.c(cold)", ["bench", "run", DD, "deskNodes", "--engine", "c"]],
  ];
  for (const [label, args] of targets) {
    if (coldSubstr && !label.includes(coldSubstr)) continue;
    const t0 = process.hrtime.bigint();
    once(args, { WB_C_CACHE: coldCache });
    console.log(`${label.padEnd(34)} one run, cold cache: ${(Number(process.hrtime.bigint() - t0) / 1e6).toFixed(1)} ms`);
  }
  rmSync(coldCache, { recursive: true, force: true });
}

if (JSON_OUT) writeFileSync(JSON_OUT, JSON.stringify({ date: new Date().toISOString(), runs: RUNS, rows }, null, 2));
console.log(`\n${rows.length} targets x ${RUNS} runs; every run exited 0 and printed no fallback note.`);