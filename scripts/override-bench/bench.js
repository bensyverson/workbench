// Times one argument-override rebuild (a Grip drag's preview: the host's `Loaded.rebuild(part, params, { args })`,
// which is kit/define's `run(fn, { args })` for a preset and kit/compose's `callGlue(…, { args })` plus the
// composition's build for a glue) on workbenches of different size, in Node. Usage: README.md.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { readPackageDir } from "../pkg/dir.js";
import { loadPreset, loadWorkbench } from "../../kit/page/host/load.js";
import { ENV } from "../lens-trial/checker/env.js";

const root = (/** @type {string} */ p) => fileURLToPath(new URL(`../../${p}`, import.meta.url));
const DRAW = "scripts/draw-trial/massaged/2026-11-26-compose";
const LENS = "scripts/lens-trial/runs/2026-11-29-sonnet";

/** @param {string} dir @param {string[]} names */
const packagesOf = (dir, names) => Object.fromEntries(names.map((n) => [n, readPackageDir(root(`${dir}/${n}`))]));

/**
 * Each workbench: how it loads, the part and the Argument address a drag would preview, and the values it moves through.
 * @type {Array<{ name: string, load: () => Promise<any>, part: string, address: string, values: (i: number) => unknown }>}
 */
export const WORKBENCHES = [
  {
    name: "draw compose demo (glue, 3 parts: maze, particles, arcade)",
    load: () => loadWorkbench({ packages: packagesOf(DRAW, ["maze", "particles", "arcade"]), glue: { path: "playable.js", text: readFileSync(root(`${DRAW}/playable.js`), "utf8") } }, ENV),
    part: "dungeon", address: "dungeon.tick:0", values: (i) => 0.1 + (i % 50) / 1000,
  },
  {
    name: "lens doublet (glue, 1 part, 4 surfaces)",
    load: () => loadWorkbench({ packages: packagesOf(LENS, ["lensbench"]), glue: { path: "workbench.js", text: readFileSync(root(`${LENS}/workbench.js`), "utf8") } }, ENV),
    part: "doublet", address: "doublet.surface#1:0", values: (i) => 62 + (i % 50) / 10,
  },
  {
    name: "lens double-gauss (preset, 1 part, 11 surfaces)",
    load: () => loadPreset({ packages: packagesOf(LENS, ["lensbench"]), package: "lensbench", example: "examples/double-gauss.js" }, ENV),
    part: "double-gauss", address: "double-gauss.surface#0:0", values: (i) => 83.6 + (i % 50) / 10,
  },
];

/** @param {number[]} xs sorted @param {number} q */
const quantile = (xs, q) => xs[Math.min(xs.length - 1, Math.floor(q * xs.length))];

/** The median, the 95th percentile and the worst of some times, in milliseconds. @param {number[]} ms */
const summary = (ms) => { const xs = [...ms].sort((a, b) => a - b); return { median: quantile(xs, 0.5), p95: quantile(xs, 0.95), max: /** @type {number} */ (xs.at(-1)) }; };

/**
 * Times `n` calls of each of two functions, taken in turn so that whatever else the machine is doing falls on both
 * alike, after `warm` untimed turns.
 * @param {(i: number) => unknown} a @param {(i: number) => unknown} b @param {number} n @param {number} warm
 */
export function timePair(a, b, n, warm) {
  for (let i = 0; i < warm; i++) { a(i); b(i); }
  /** @type {number[]} */
  const as = [];
  /** @type {number[]} */
  const bs = [];
  for (let i = 0; i < n; i++) {
    const t0 = performance.now();
    a(i);
    const t1 = performance.now();
    b(i);
    as.push(t1 - t0);
    bs.push(performance.now() - t1);
  }
  return { a: summary(as), b: summary(bs) };
}

/**
 * One workbench's figures: a rebuild with one argument overridden, and the same rebuild with none (what the override adds).
 * @param {(typeof WORKBENCHES)[number]} w @param {number} n @param {number} warm
 */
export async function measure(w, n, warm) {
  const loaded = await w.load();
  const errors = loaded.diagnostics.filter((/** @type {any} */ d) => d.severity === "error");
  if (!loaded.rebuild || errors.length) throw new Error(`${w.name} did not load: ${errors.map((/** @type {any} */ d) => `${d.code} ${d.message}`).join("; ")}`);
  const params = {};
  const { a: override, b: plain } = timePair((i) => loaded.rebuild(w.part, params, { args: { [w.address]: w.values(i) } }), () => loaded.rebuild(w.part, params, {}), n, warm);
  return { name: w.name, address: w.address, override, plain, added: override.median - plain.median };
}

/** @param {string[]} argv */
async function main(argv) {
  const flag = (/** @type {string} */ k, /** @type {number} */ d) => { const i = argv.indexOf(k); return i < 0 ? d : Number(argv[i + 1]); };
  const n = flag("--n", 2000);
  const warm = flag("--warm", 500);
  if (!Number.isInteger(n) || n < 1 || !Number.isInteger(warm) || warm < 0) { console.error("usage: node scripts/override-bench/bench.js [--n <runs>] [--warm <untimed runs>] [--json]"); process.exit(2); }
  const out = [];
  for (const w of WORKBENCHES) out.push(await measure(w, n, warm));
  if (argv.includes("--json")) { console.log(JSON.stringify({ n, warm, node: process.version, results: out }, null, 2)); return; }
  const f = (/** @type {number} */ x) => x.toFixed(3).padStart(7);
  console.log(`one override rebuild, ms (n=${n}, warm=${warm}, node ${process.version}); a display frame is 16.7 ms`);
  for (const r of out) {
    console.log(`${r.name}\n  override ${r.address}: median ${f(r.override.median)}  p95 ${f(r.override.p95)}  max ${f(r.override.max)}\n  no override:${" ".repeat(Math.max(1, r.address.length - 1))}median ${f(r.plain.median)}  p95 ${f(r.plain.p95)}  max ${f(r.plain.max)}\n  the override adds (median − median): ${f(r.added)}`);
  }
}

if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) await main(process.argv.slice(2));
