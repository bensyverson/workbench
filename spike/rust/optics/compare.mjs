// Bit-exact check: compare.mjs [K] [hypot-mode] [native-out.bin dir]
// Traces two jobs (object at infinity, object at 500 mm) with the JS original and the wasm, and compares every output
// float with Object.is. Optionally compares a native-Rust output file too (see README).
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { scene, makeJob, runJs } from "./job.mjs";
import { load } from "./shim.mjs";

const K = Number(process.argv[2] ?? 40);
const mode = Number(process.argv[3] ?? 0);
const outDir = new URL("./out/", import.meta.url).pathname;
mkdirSync(outDir, { recursive: true });

const KIND = { null: 0, miss: 1, tir: 2, blocked: 3, through: 4 };
function js2words(r) {
  if (r === null) return [KIND.null, 0, 0, 0, 0, 0, 0, 0, 0];
  if (!r.ok) return r.blocked ? [KIND.tir, r.at, 0, 0, 0, 0, 0, 0, r.pts.length] : [KIND.miss, 0, 0, 0, 0, 0, 0, 0, r.pts.length];
  if (r.blocked) return [KIND.blocked, r.at, 0, 0, 0, 0, 0, 0, r.pts.length];
  return [KIND.through, 0, r.x, r.y, r.z, r.dx, r.dy, r.dz, r.pts.length];
}

const wasm = load();
wasm.setHypot(mode);
let total = 0, match = 0;
const mism = {};
const WIDE = [0, 0.3, 0.6, 0.9, 1.2, 1.5, 1.8]; // past the sensor corner, to get vignetted and lost rays
export const SCENES = [
  ["infinity", 1e6, undefined, 2],
  ["finite-500mm", 500, undefined, 2],
  ["infinity-wide-f1.2", 1e6, WIDE, 1.2],
  ["finite-300mm-wide", 300, WIDE, 1.2],
];
for (const [label, objdist, fr, fn] of SCENES) {
  const sc = scene("double-gauss", objdist, fr, fn);
  const job = makeJob(sc, K);
  writeFileSync(`${outDir}job-${label}.bin`, Buffer.from(job.words.buffer));
  const js = runJs(sc.sys, job.rays);
  const got = wasm.batch(job.words, job.rays.length);
  const kinds = [0, 0, 0, 0, 0];
  let m = 0, t = 0, badRays = 0;
  const expectedAll = new Float64Array(job.rays.length * 9);
  for (let k = 0; k < job.rays.length; k++) {
    const e = js2words(js[k]);
    expectedAll.set(e, k * 9);
    kinds[e[0]]++;
    let bad = false;
    for (let i = 0; i < 9; i++) {
      t++;
      if (Object.is(e[i], got[k * 9 + i])) m++;
      else {
        bad = true;
        const key = `${label} field ${i}`;
        mism[key] = (mism[key] ?? 0) + 1;
      }
    }
    if (bad) badRays++;
  }
  writeFileSync(`${outDir}expected-${label}.bin`, Buffer.from(expectedAll.buffer));
  console.log(`${label}: rays=${job.rays.length} floats=${t} matched=${m} mismatched=${t - m} raysWithMismatch=${badRays} kinds(null,miss,tir,blocked,through)=${kinds}`);
  total += t;
  match += m;
}
console.log(`hypot mode ${mode}: TOTAL floats=${total} matched=${match} mismatched=${total - match}`);
if (Object.keys(mism).length) console.log("mismatches by output field (0 kind,1 at,2 x,3 y,4 z,5 dx,6 dy,7 dz,8 npts):", mism);

// native output, if present for this mode
for (const [label] of SCENES) {
  const p = `${outDir}native-${label}-${mode}.bin`;
  if (!existsSync(p)) continue;
  const nat = new Float64Array(new Uint8Array(readFileSync(p)).buffer);
  const exp = new Float64Array(new Uint8Array(readFileSync(`${outDir}expected-${label}.bin`)).buffer);
  let m = 0;
  for (let i = 0; i < exp.length; i++) if (Object.is(exp[i], nat[i])) m++;
  console.log(`native vs JS ${label}: floats=${exp.length} matched=${m} mismatched=${exp.length - m}`);
}
