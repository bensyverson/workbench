// The run checks of round 8's check.sh: calls the leg's functions through `wb bench run` and compares them
// with the JavaScript original's answers: the small functions' from the original geometry.js, computed here; the
// tracer's (firstOrder, traceRay, aimedRay, atPlane) from the ports' goldens, which scripts/parity/bench-ports.js
// writes from the original paraxial.js and trace.js. The tracer's types are the leg's own, so its inputs and results
// go through SHAPES, one adapter per shape the legs chose; a new shape needs a new adapter.
// Usage: node check-r8-run.mjs <wb binary> <optics.bench>. Exit 1 when a check fails.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";

const [wb, file] = process.argv.slice(2);
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const geo = await import(path.join(root, "examples/gallery/lens-bench/lensbench/optics/geometry.js"));

const TOLERANCE = 1e-9; // relative; the leg's math functions may differ from JavaScript's in the last bits

/** A leg's JSON answer or an error text. `Infinity` and `NaN`, which Bench's writer prints bare, come back as numbers. */
function run(fn, args) {
  const r = spawnSync(wb, ["bench", "run", file, fn, JSON.stringify(args)], { encoding: "utf8" });
  if (r.status !== 0) return { error: `exit ${r.status}: ${(r.stderr || r.stdout).trim()}` };
  const text = r.stdout.replace(/-?Infinity|NaN/g, (t) => `"${t}"`);
  return { value: JSON.parse(text, (_k, v) => (v === "Infinity" ? Infinity : v === "-Infinity" ? -Infinity : v === "NaN" ? NaN : v)) };
}

/** Numbers within TOLERANCE, everything else equal, objects compared by the expected one's keys. */
function same(got, want) {
  if (typeof want === "number") {
    if (!Number.isFinite(want)) return Object.is(got, want) || (Number.isNaN(want) && Number.isNaN(got));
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

// ---- the tracer, against the ports' goldens

const TRACER_TOLERANCE = 1e-12; // as the Rust ports test holds the aimed rays (crates/bench-eval/tests/it/ports.rs)
const golden = JSON.parse(readFileSync(path.join(root, "crates/bench-eval/tests/golden/ports-optics.json"), "utf8"));
const source = readFileSync(file, "utf8");

/** The golden's words ("inf", "-0", numbers) as numbers. */
const words = (text) => text.trim().split(/\s+/).map((w) => (w === "inf" ? Infinity : w === "-inf" ? -Infinity : w === "nan" ? NaN : Number(w)));

/** How each leg's tracer types take the golden's rays and field points, and read its results back. */
const SHAPES = {
  // Rays as six floats, a record for a field point, `miss`/`totalInternal`, a `through(ray, pts)`.
  flat: {
    ray: ([x, y, z, dx, dy, dz]) => ({ x, y, z, dx, dy, dz }),
    cfg: (c) => ({ dist: c.dist, theta: c.theta ?? 0, height: c.height ?? 0 }),
    kinds: { miss: 0, totalInternal: 1, blocked: 2, through: 3 },
    finalRay: (t) => [t.ray.x, t.ray.y, t.ray.z, t.ray.dx, t.ray.dy, t.ray.dz],
  },
  // Rays as two vec3, a union for a field point, `missed`/`reflected`, a `through(pos, dir, pts)`.
  vec: {
    ray: ([x, y, z, dx, dy, dz]) => ({ pos: [x, y, z], dir: [dx, dy, dz] }),
    cfg: (c) => (c.dist === 0 ? { case: "infinity", theta: c.theta } : { case: "finite", dist: c.dist, height: c.height }),
    kinds: { missed: 0, reflected: 1, blocked: 2, through: 3 },
    finalRay: (t) => [...t.pos, ...t.dir],
  },
};
const shape = /union\s+TraceResult\b/.test(source) ? SHAPES.vec : /union\s+Trace\b/.test(source) ? SHAPES.flat : null;

/** A leg's trace result as the golden's numbers: kind, at, the final ray and where it meets zPlane, the points. */
function flatTrace(t, zPlane) {
  if (t === null) return [-1];
  const kind = shape.kinds[t.case];
  if (kind === undefined) throw new Error(`the trace case "${t.case}" is not in the adapter`);
  const xs = [kind, t.at ?? -1];
  if (kind === 3) {
    const [x, y, z, dx, dy, dz] = shape.finalRay(t);
    const k = (zPlane - z) / dz;
    xs.push(x, y, z, dx, dy, dz, x + k * dx, y + k * dy);
  }
  xs.push(t.pts.length, ...t.pts.flat());
  return xs;
}

/** About `n` of the cases, spread evenly, with the first few of each kind so every kind is exercised. */
function sample(cases, n, kindOf) {
  const picked = new Set();
  const seen = {};
  cases.forEach((c, i) => {
    const k = kindOf(c);
    seen[k] = (seen[k] ?? 0) + 1;
    if (seen[k] <= 3) picked.add(i);
  });
  const step = Math.max(1, Math.floor(cases.length / n));
  for (let i = 0; i < cases.length; i += step) picked.add(i);
  return [...picked].sort((a, b) => a - b);
}

/** Equal numbers within the tracer's tolerance (relative above 1, as the Rust ports test). */
function near(got, want) {
  if (!Number.isFinite(want) || !Number.isFinite(got)) return Object.is(got, want) || (Number.isNaN(got) && Number.isNaN(want));
  return Math.abs(got - want) <= TRACER_TOLERANCE * Math.max(1, Math.abs(want));
}

function checkTrace(label, fn, args, wantText, zPlane) {
  const { value, error } = run(fn, args);
  if (error !== undefined) {
    console.log(`FAIL ${label}: ${fn} did not run: ${error}`);
    failed++;
    return;
  }
  const want = words(wantText);
  let got;
  try {
    got = flatTrace(value, zPlane);
  } catch (e) {
    console.log(`FAIL ${label}: ${e.message}`);
    failed++;
    return;
  }
  if (got.length === want.length && want.every((w, i) => near(got[i], w))) console.log(`ok   ${label}`);
  else {
    console.log(`FAIL ${label}: ${fn} gave ${JSON.stringify(got)}, the original gives ${JSON.stringify(want)}`);
    failed++;
  }
}

if (shape === null) {
  console.log("FAIL tracer: the file declares neither `union TraceResult` nor `union Trace`; check-r8-run.mjs has an adapter for each and needs one for this shape");
  failed++;
} else {
  for (const i of sample(golden.firstOrder, 12, (c) => c.lens)) {
    const c = golden.firstOrder[i];
    const label = `firstOrder(${c.sys}, ${c.objDist})`;
    const { value, error } = run("firstOrder", [golden.systems[c.sys], c.objDist]);
    if (error !== undefined) {
      console.log(`FAIL ${label}: did not run: ${error}`);
      failed++;
      continue;
    }
    const want = words(c.want);
    const got = [value.ok ? 1 : 0, value.efl, ...value.imgZ, ...value.infZ, value.ys, value.mag, value.lastZ];
    const ok = got.length === want.length && want.every((w, j) => near(got[j], w));
    console.log(ok ? `ok   ${label}` : `FAIL ${label}: gave ${JSON.stringify(got)}, the original gives ${JSON.stringify(want)}`);
    if (!ok) failed++;
  }
  for (const i of sample(golden.raw, 50, (c) => c.want.split(" ")[0])) {
    const c = golden.raw[i];
    checkTrace(`traceRay(raw #${i}: ${c.sys}, w=${c.w}, upTo=${c.upTo}, noClip=${c.noClip})`, "traceRay", [golden.systems[c.sys], c.w, shape.ray(c.ray), c.upTo, c.noClip], c.want, 0);
  }
  for (const i of sample(golden.aimed, 50, (c) => c.want.split(" ")[0])) {
    const c = golden.aimed[i];
    checkTrace(`aimedRay(aimed #${i}: ${c.sys}, w=${c.w}, p=(${c.px}, ${c.py}))`, "aimedRay", [golden.systems[c.sys], c.w, shape.cfg(c.cfg), c.px, c.py], c.want, c.zImg);
  }
  // atPlane on its own: through rays from the goldens, the plane at the image.
  for (const c of golden.aimed.filter((c) => c.want.startsWith("3 ")).slice(0, 3)) {
    const w = words(c.want);
    check(`atPlane(z = ${c.zImg})`, "atPlane", [shape.ray(w.slice(2, 8)), c.zImg], [w[8], w[9]]);
  }
}

console.log(failed === 0 ? "run checks: all passed" : `run checks: ${failed} failed`);
process.exit(failed === 0 ? 0 : 1);
