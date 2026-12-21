// Where the f32 error enters: the fan's rays traced again (emulate.js) with one group of expressions at one surface in
// f32 and all else in f64. First it holds the emulation, all in f32, to the interpreter's f32 hits bit for bit.
// `node scripts/lens-precision/attribute.js [--nm 587.6] [--field 20] [--arrived 2000]`
import { parseArgs } from "node:util";
import { GROUPS, trace } from "./emulate.js";
import { fanRows, ROOT } from "./run.js";
import { imageZ, surfacesAt, Z_START } from "./sonnar.js";
import { percentile, WIDTH } from "./stats.js";

const { values } = parseArgs({ options: { nm: { type: "string" }, field: { type: "string" }, arrived: { type: "string" } } });
const nm = Number(values.nm ?? 587.6);
const fieldDeg = Number(values.field ?? 20);
const lens = surfacesAt(nm);
const zi = imageZ();
const field = (fieldDeg * Math.PI) / 180;
const heading = [0, Math.sin(field), Math.cos(field)];
const rows = await fanRows({ nm, fieldDeg, arrived: Number(values.arrived ?? 2000), seed: 4242, form: 0, renorm: false, offset: 0, glassIn32: false }, process.env.WB ?? `${ROOT}target/debug/wb`, "tree");

/** @type {number[][]} */
const origins = [];
let checked = 0;
for (let i = 0; i < rows.length; i += WIDTH) {
  const origin = [rows[i], rows[i + 1], Z_START];
  const bench = rows.slice(i + 9, i + 13);
  const got = trace(lens, origin, heading, zi, () => true);
  const same = got.code === bench[2] && (got.code === 0 ? got.x === bench[0] && got.y === bench[1] : got.at === bench[3]);
  if (!same) throw new Error(`the emulation leaves the interpreter at ray ${i / WIDTH}: ${JSON.stringify(got)} against ${JSON.stringify(bench)}`);
  checked++;
  if (rows[i + 4] === 0 && got.code === 0) origins.push(origin);
}

const exact = origins.map((o) => trace(lens, o, heading, zi, () => false));
/** RMS and worst transverse difference, um, with `single` in f32. @param {Parameters<typeof trace>[4]} single */
function error(single) {
  const e = origins.map((o, i) => {
    const got = trace(lens, o, heading, zi, single);
    return got.code === 0 ? Math.hypot(got.x - exact[i].x, got.y - exact[i].y) * 1000 : NaN;
  });
  const kept = e.filter((v) => !Number.isNaN(v));
  return { rms: Math.sqrt(kept.reduce((a, v) => a + v * v, 0) / kept.length), worst: percentile(kept, 100) };
}

const g = (/** @type {number} */ v) => (v === 0 ? "0" : v.toPrecision(2));
console.log(`${nm} nm, ${fieldDeg} deg: emulation equals the interpreter's f32 on all ${checked} rays; ${origins.length} rays compared`);
console.log(`\nRMS um with one group of expressions at one surface in f32 (surface ${lens.length + 1} is the image plane)`);
console.log(`| surface | r mm | max incidence deg | ${GROUPS.join(" | ")} | whole surface |`);
console.log(`|---|---|---|${GROUPS.map(() => "---|").join("")}---|`);
for (let s = 0; s <= lens.length; s++) {
  const incidence = s < lens.length ? Math.max(...exact.map((t) => (Math.acos(Math.min(1, Math.abs(t.cosines[s]))) * 180) / Math.PI)) : NaN;
  const cells = GROUPS.map((group) => g(error((x, i) => x === group && i === s).rms));
  console.log(`| ${s + 1} | ${s < lens.length ? lens[s].r : "-"} | ${Number.isNaN(incidence) ? "-" : incidence.toFixed(1)} | ${cells.join(" | ")} | ${g(error((_, i) => i === s).rms)} |`);
}
console.log(`\n| group at every surface | RMS um | worst um | RMS um with this group alone left in f64 |\n|---|---|---|---|`);
for (const group of GROUPS) {
  const alone = error((x) => x === group);
  console.log(`| ${group} | ${g(alone.rms)} | ${g(alone.worst)} | ${g(error((x) => x !== group).rms)} |`);
}
const all = error(() => true);
console.log(`| all (f32) | ${g(all.rms)} | ${g(all.worst)} | - |`);
