// Runs lens.bench's fan for each wavelength and field on the interpreter (the f32 reference) and prints the statistics.
// `node scripts/lens-precision/run.js --help`.
import { execFile } from "node:child_process";
import { fileURLToPath } from "node:url";
import { parseArgs, promisify } from "node:util";
import { realRay, SONNAR } from "../guide-trial/ladder/lens-oracle.js";
import { fanStats, WIDTH } from "./stats.js";
import { aperture, FIELDS, imageZ, RADIUS, surfacesAt, WAVELENGTHS, Z_START } from "./sonnar.js";

export const ROOT = fileURLToPath(new URL("../../", import.meta.url));
export const BENCH = fileURLToPath(new URL("./lens.bench", import.meta.url));
export const FORMS = ["center", "center-stable", "vertex", "vertex-stable"];

/**
 * @typedef {{ nm: number, fieldDeg: number, arrived: number, seed: number, form: number, renorm: boolean, offset: number, glassIn32: boolean }} Run
 */

/** One fan's rows from the interpreter. @param {Run} r @param {string} wb @param {string} engine @returns {Promise<number[]>} */
export async function fanRows(r, wb, engine) {
  const fan = { field: (r.fieldDeg * Math.PI) / 180, nm: r.nm, arrived: r.arrived, radius: RADIUS, zStart: Z_START, zImage: imageZ(), offset: r.offset, seed: r.seed, form: r.form, renorm: r.renorm, glassIn32: r.glassIn32 };
  const args = ["bench", "run", BENCH, "fan", JSON.stringify([surfacesAt(r.nm), fan]), "--engine", engine, "--steps", "2000000000"];
  const { stdout } = await promisify(execFile)(wb, args, { cwd: ROOT, maxBuffer: 1 << 29 });
  return JSON.parse(stdout);
}

/** The largest distance, um, of the Bench f64 hits from the lens task's oracle (which only takes rays parallel to the axis). @param {number[]} rows @param {number} nm */
export function oracleGapUm(rows, nm) {
  const zi = imageZ();
  let worst = 0;
  for (let i = 0; i < rows.length; i += WIDTH) {
    const [ox, oy, x, y, code] = rows.slice(i, i + 5);
    const hit = realRay(SONNAR, nm, ox, oy, Z_START, zi);
    if ((hit === null) !== (code !== 0)) return Infinity;
    if (hit !== null) worst = Math.max(worst, Math.hypot(hit[0] - x, hit[1] - y) * 1000);
  }
  return worst;
}

/** `jobs` run `width` at a time, results in order. @template T @param {(() => Promise<T>)[]} jobs @param {number} width */
export async function pool(jobs, width) {
  /** @type {T[]} */
  const out = new Array(jobs.length);
  let next = 0;
  await Promise.all(
    Array.from({ length: width }, async () => {
      while (next < jobs.length) {
        const i = next++;
        out[i] = await jobs[i]();
      }
    }),
  );
  return out;
}

const HELP = `usage: node scripts/lens-precision/run.js [flags]
  --arrived <n>     rays the f64 trace must bring to the image per fan (default 10000)
  --seed <n>        Park-Miller seed (default 4242)
  --form <name>     ${FORMS.join(", ")} (default center)
  --renorm          renormalize the direction after each surface
  --offset <mm>     add this to every z before rounding (default 0: the lens's own frame)
  --glass32         compute each index in f32 from the Sellmeier coefficients
  --fields <list>   degrees (default ${FIELDS.join(",")})
  --wavelengths <list>  nm (default ${WAVELENGTHS.join(",")})
  --engine <name>   wb bench run's (default tree, the reference)
  --jobs <n>        processes at once (default 4)
  --json            one JSON line
$WB names the binary (default target/debug/wb).`;

async function main() {
  const { values } = parseArgs({
    options: { arrived: { type: "string" }, seed: { type: "string" }, form: { type: "string" }, renorm: { type: "boolean" }, offset: { type: "string" }, glass32: { type: "boolean" }, fields: { type: "string" }, wavelengths: { type: "string" }, engine: { type: "string" }, jobs: { type: "string" }, json: { type: "boolean" }, help: { type: "boolean" } },
  });
  if (values.help) return console.log(HELP);
  const form = FORMS.indexOf(values.form ?? "center");
  if (form < 0) throw new Error(`--form is one of ${FORMS.join(", ")}`);
  const wb = process.env.WB ?? `${ROOT}target/debug/wb`;
  const engine = values.engine ?? "tree";
  const list = (/** @type {string | undefined} */ s, /** @type {number[]} */ d) => (s === undefined ? d : s.split(",").map(Number));
  const offset = Number(values.offset ?? 0);
  const fans = list(values.wavelengths, WAVELENGTHS).flatMap((nm) =>
    list(values.fields, FIELDS).map((fieldDeg) => ({ nm, fieldDeg, arrived: Number(values.arrived ?? 10000), seed: Number(values.seed ?? 4242), form, renorm: values.renorm ?? false, offset, glassIn32: values.glass32 ?? false })),
  );
  const results = await pool(
    fans.map((f) => async () => {
      const rows = await fanRows(f, wb, engine);
      const oracleUm = f.fieldDeg === 0 && f.offset === 0 ? oracleGapUm(rows, f.nm) : null;
      return { nm: f.nm, fieldDeg: f.fieldDeg, ...fanStats(rows), oracleUm };
    }),
    Number(values.jobs ?? 4),
  );
  const a = aperture();
  if (values.json) return console.log(JSON.stringify({ form: FORMS[form], renorm: values.renorm ?? false, offset, results }));
  console.log(`form ${FORMS[form]}${values.renorm ? ", renormalized" : ""}, offset ${offset} mm, index ${values.glass32 ? "f32" : "f64 rounded once"}, engine ${engine}`);
  console.log(`EFL ${a.efl.toFixed(3)} mm; widest beam on axis f/${a.fnumber.toFixed(3)}; Airy radius at 587.6 nm ${a.airyUm(a.fnumber, 587.6).toFixed(2)} um (f/2: ${a.airyUm(2, 587.6).toFixed(2)} um)`);
  console.log("| nm | field | rays | compared | median um | p99 um | worst um | lost | gained | other | RMS f64 um | RMS f32 um | f64 floor um | oracle um |");
  console.log("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
  const g = (/** @type {number} */ v) => v.toPrecision(3);
  for (const r of results) console.log(`| ${r.nm} | ${r.fieldDeg} | ${r.rays} | ${r.compared} | ${g(r.medianUm)} | ${g(r.p99Um)} | ${g(r.worstUm)} | ${r.lost} | ${r.gained} | ${r.otherReason} | ${r.rms64Um.toFixed(3)} | ${r.rms32Um.toFixed(3)} | ${g(r.floorWorstUm)}${r.floorMismatch ? ` (${r.floorMismatch} disagree)` : ""} | ${r.oracleUm === null ? "-" : g(r.oracleUm)} |`);
}

if (process.argv[1] === fileURLToPath(import.meta.url)) await main();
