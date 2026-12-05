// The run checks of round 8's check.sh: calls the leg's functions through `wb bench run` and compares them
// with the JavaScript original's answers (computed here, from the original geometry.js).
// Usage: node check-r8-run.mjs <wb binary> <optics.bench>. Exit 1 when a check fails.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";

const [wb, file] = process.argv.slice(2);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const geo = await import(path.join(root, "examples/gallery/lens-bench/lensbench/optics/geometry.js"));

const TOLERANCE = 1e-9; // relative; the leg's math functions may differ from JavaScript's in the last bits

/** A leg's JSON answer or an error text. */
function run(fn, args) {
  const r = spawnSync(wb, ["bench", "run", file, fn, JSON.stringify(args)], { encoding: "utf8" });
  if (r.status !== 0) return { error: `exit ${r.status}: ${(r.stderr || r.stdout).trim()}` };
  return { value: JSON.parse(r.stdout) };
}

/** Numbers within TOLERANCE, everything else equal, objects compared by the expected one's keys. */
function same(got, want) {
  if (typeof want === "number") {
    return typeof got === "number" && Math.abs(got - want) <= TOLERANCE * Math.max(1, Math.abs(want));
  }
  if (Array.isArray(want)) return Array.isArray(got) && got.length === want.length && want.every((w, i) => same(got[i], w));
  if (want && typeof want === "object") return got && typeof got === "object" && Object.keys(want).every((k) => same(got[k], want[k]));
  return got === want;
}

let failed = 0;
function check(label, fn, args, want) {
  const { value, error } = run(fn, args);
  if (error !== undefined) {
    console.log(`FAIL ${label}: ${fn}(${JSON.stringify(args).slice(1, -1)}) did not run: ${error}`);
    failed++;
  } else if (!same(value, want)) {
    console.log(`FAIL ${label}: ${fn}(${JSON.stringify(args).slice(1, -1)}) gave ${JSON.stringify(value)}, the original gives ${JSON.stringify(want)}`);
    failed++;
  } else {
    console.log(`ok   ${label}`);
  }
}

for (const [r, y] of [[50, 10], [-50, 10], [0, 3], [20, 30], [-8.5, 8.5], [1e3, 0]]) {
  check(`sag(${r}, ${y})`, "sag", [r, y], geo.sag(r, y));
}
check("indices(1.5168, 64.17)", "indices", [1.5168, 64.17], geo.indices(1.5168, 64.17));
check("indices(1.8, 25)", "indices", [1.8, 25], geo.indices(1.8, 25));
check('codeIndex("517642")', "codeIndex", ["517642"], geo.codeIndex("517642"));
check('codeIndex("785257")', "codeIndex", ["785257"], geo.codeIndex("785257"));

// Every optional field is given, so a leg that declared one optional and one required still takes the same JSON.
const lens = [
  { radius: 20, size: 30, glass: "517642", t: 0.01, stop: false },
  { radius: -20, size: 10, glass: "air", t: 0, stop: false },
];
const asWritten = lens.map((s) => ({ ...s }));
check("geometryProblems(a crossing lens)", "geometryProblems", [lens], geo.geometryProblems(asWritten));
const fine = [
  { radius: 60, size: 20, glass: "517642", t: 6, stop: false },
  { radius: -60, size: 20, glass: "air", t: 10, stop: true },
];
check("geometryProblems(a second lens)", "geometryProblems", [fine], geo.geometryProblems(fine));

console.log(failed === 0 ? "run checks: all passed" : `run checks: ${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
