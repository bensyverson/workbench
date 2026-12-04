// The lens task's oracle and inputs. Each entry's `oracle` calls the original JavaScript (examples/gallery/lens-bench)
// and shapes its answer as the declared signature has it; `cases` makes the arguments, seeded, from the example lenses,
// perturbations of them and made-up stacks. Nothing here is given to a leg.
import { readFileSync, readdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

/** @import { Random } from "../../checker/random.js" */

const BENCH = new URL("../../../../examples/gallery/lens-bench/lensbench/", import.meta.url);
// Loaded by URL, so the type check does not take the untyped originals in.
const original = (/** @type {string} */ name) => /** @type {Promise<any>} */ (import(new URL(`optics/${name}.js`, BENCH).href));
const { buildSystem, geometryProblems, indices, sag, parseCatalog } = await original("geometry");
const { firstOrder } = await original("paraxial");
const { traceRay, atPlane, aimedRay } = await original("trace");
const { setup, sensorSides, pupilGrid } = await original("setup");
const { chiefAt, spotField, spotStats, statsAt, bestShift, diffractionMtf, mtfCurve, spotReport } = await original("spots");
const { fan, lsa, curvature } = await original("fans");

const CATALOG = parseCatalog(readFileSync(new URL("glasses.csv", BENCH), "utf8"));
const CATALOG_LIST = Object.entries(CATALOG).map(([code, g]) => ({ code, nd: /** @type {any} */ (g).nd, vd: /** @type {any} */ (g).vd }));

/** The example lenses' surfaces, read by running each example file against a builder that only records them. */
function examples() {
  const dir = new URL("examples/", BENCH);
  return readdirSync(fileURLToPath(dir)).filter((f) => f.endsWith(".js")).sort().map((f) => {
    const text = readFileSync(new URL(f, dir), "utf8").replace(/^import .*$/gm, "").replace("export default", "return");
    /** @type {{ surface: any[], params: Record<string, number> }} */
    const out = { surface: [], params: {} };
    const chain = { param: (/** @type {string} */ n, /** @type {{ value: number }} */ p) => { out.params[n] = p.value; return chain; }, surface: (/** @type {any} */ s) => { out.surface.push(s); return chain; } };
    new Function("lens", text)(() => chain)({});
    return out;
  });
}
const LENSES = examples();

/** A lens's surfaces: an example, an example perturbed, or a made-up stack. @param {Random} r @param {number} i */
function surfaces(r, i) {
  if (i < LENSES.length) return LENSES[i].surface.map((s) => ({ ...s }));
  if (r.chance(0.75)) {
    return r.pick(LENSES).surface.map((s) => {
      const o = { ...s, radius: s.radius * (1 + r.between(-0.15, 0.15)), size: s.size * (1 + r.between(-0.2, 0.2)) };
      if (s.t !== undefined) o.t = s.t * (1 + r.between(-0.2, 0.2));
      return o;
    });
  }
  const n = r.int(2, 8);
  const stopAt = r.int(0, n - 1);
  return Array.from({ length: n }, (_, k) => {
    const stop = k === stopAt && r.chance(0.9);
    /** @type {any} */
    const s = { radius: stop || r.chance(0.2) ? 0 : (r.chance(0.5) ? 1 : -1) * r.between(8, 200), glass: k === n - 1 || r.chance(0.35) ? "air" : r.chance(0.08) ? "999999" : r.pick(CATALOG_LIST).code, size: r.between(3, 25) };
    if (k < n - 1) s.t = r.between(0, 15);
    if (stop) s.stop = true;
    return s;
  });
}

/** The original's system, without its error messages. @param {any[]} surface */
const system = (surface) => {
  const s = buildSystem(surface, CATALOG);
  return { surf: s.surf, stopI: s.stopI, rs: 0 };
};

/** @param {Random} r */
const params = (r) => ({ sensor: r.between(5, 90), fnumber: r.between(0.9, 16), objdist: r.chance(0.6) ? 1000000 : r.between(150, 5000) });

/**
 * A lens whose setup is ok, with its params and focus: what the entries that start from a solve take.
 * @param {Random} r @param {number} i
 */
function solvable(r, i) {
  for (let k = 0; ; k++) {
    const sys = system(surfaces(r, k === 0 ? i : LENSES.length + k));
    const p = i < LENSES.length && k === 0 ? /** @type {any} */ ({ ...LENSES[i].params }) : params(r);
    const focus = r.chance(0.5) ? 0 : r.between(-1.5, 1.5);
    if (setup({ ...sys }, p, focus).ok) return { sys, params: p, focus };
  }
}

/** The original's S for a copy of the arguments (setup writes sys.rs). @param {any} sys @param {any} p @param {number} focus */
const solve = (sys, p, focus) => setup({ ...sys }, p, focus);

/** A system with the stop opening setup gives it. @param {Random} r @param {number} i */
function opened(r, i) {
  const s = solvable(r, i);
  const S = solve(s.sys, s.params, s.focus);
  return { ...s, sys: S.sys, S };
}

/** @param {Random} r @param {any} sys */
function ray(r, sys) {
  const semi = sys.surf[0].semi;
  const theta = r.chance(0.15) ? r.between(-1.4, 1.4) : r.between(-0.35, 0.35);
  const phi = r.between(-0.2, 0.2);
  const dz = Math.cos(theta) * Math.cos(phi);
  return { x: r.between(-1.2, 1.2) * semi, y: r.between(-1.2, 1.2) * semi, z: -12, dx: Math.sin(phi), dy: -Math.sin(theta) * Math.cos(phi), dz: r.chance(0.03) ? 0 : dz };
}

const WAVES = [[1], [0, 1, 2]];

/** @param {Random} r @param {number} n */
const spots = (r, n) => Array.from({ length: n }, () => ({ w: r.int(0, 2), x: r.between(-0.2, 0.2), y: r.between(-0.2, 0.2), sx: r.between(-0.4, 0.4), sy: r.between(-0.4, 0.4) }));

/** @param {any} r  a field of the original's spotField */
const fieldOf = (r) => ({ pts: r.pts, cx: r.cx, cy: r.cy, vign: r.vign });

/** @param {any} message  the original's geometry message, as the declared record */
function problem(message) {
  const radius = /radius .* is smaller/.test(message.message);
  return { index: message.index, kind: radius ? "radius" : "edge", gap: !radius && message.message.includes("the air gap"), y: radius ? 0 : Number(/at height ([^,]+),/.exec(message.message)?.[1]) };
}

/** @type {import("../../checker/spec.js").TaskSpec} */
export const spec = {
  indices: { n: 200, cases: (r) => [r.between(1, 2), r.between(20, 95)], oracle: indices },
  sag: { n: 300, cases: (r, i) => (i < 4 ? [[0, 3], [10, 20], [-10, 3], [10, -10]][i] : [(r.chance(0.5) ? 1 : -1) * r.between(1, 100), r.between(-40, 40)]), oracle: sag },
  geometryProblems: { n: 200, cases: (r, i) => [surfaces(r, i).map((s) => (r.chance(0.15) ? { ...s, size: s.size * 4 } : s))], oracle: (surface) => geometryProblems(surface).map(problem) },
  buildSystem: {
    n: 150,
    cases: (r, i) => [surfaces(r, i), CATALOG_LIST],
    oracle: (surface, catalog) => {
      const s = buildSystem(surface, Object.fromEntries(catalog.map((/** @type {any} */ g) => [g.code, g])));
      return { surf: s.surf, stopI: s.stopI, rs: 0, unknown: s.errors.map((/** @type {string} */ e) => Number(/^surface (\d+)/.exec(e)?.[1]) - 1) };
    },
  },
  firstOrder: { n: 200, cases: (r, i) => [system(surfaces(r, i)), r.chance(0.5) ? 0 : r.between(100, 5000)], oracle: firstOrder },
  traceRay: {
    n: 400,
    cases: (r, i) => { const sys = system(surfaces(r, i)); sys.rs = r.between(0.2, 1) * (sys.surf[sys.stopI]?.semi ?? 5); return [sys, r.int(0, 2), ray(r, sys), r.chance(0.7) ? -1 : r.int(0, sys.surf.length - 1), r.chance(0.2)]; },
    oracle: traceRay,
  },
  atPlane: { n: 100, cases: (r) => [{ x: r.between(-5, 5), y: r.between(-5, 5), z: r.between(0, 80), dx: r.between(-0.3, 0.3), dy: r.between(-0.3, 0.3), dz: r.between(0.5, 1) }, r.between(-20, 200)], oracle: atPlane },
  aimedRay: {
    n: 250,
    cases: (r, i) => { const s = opened(r, i); const f = r.chance(0.2) ? r.between(1, 3) : r.between(0, 1); return [s.sys, r.int(0, 2), s.S.cfg(f), r.between(-1.2, 1.2), r.between(-1.2, 1.2)]; },
    oracle: aimedRay,
  },
  setup: {
    n: 200,
    // a stop opening of its own, which setup replaces for a lens it opens and leaves for one it does not
    cases: (r, i) => [{ ...system(surfaces(r, i)), rs: r.chance(0.7) ? r.between(0.1, 30) : 0 }, params(r), r.between(-1, 1)],
    oracle: (sys, p, focus) => {
      const S = setup(sys, p, focus);
      const { ok, objDist, half, fnumber, sensor, widest, fMax, fEff, zImg, epd, fo } = S;
      return { ok, objDist, focus: S.focus, half, fnumber, sensor, widest, fMax, fEff, zImg, epd, rs: S.sys.rs, fo };
    },
  },
  fieldConfig: { n: 200, cases: (r, i) => [system(surfaces(r, i)), params(r), r.between(-1, 1), r.between(0, 1)], oracle: (sys, p, focus, f) => setup(sys, p, focus).cfg(f) },
  sensorSides: { n: 50, cases: (r) => [r.between(5, 90)], oracle: sensorSides },
  pupilGrid: { n: 7, cases: (_r, i) => [i], oracle: pupilGrid },

  diffractionMtf: { n: 200, cases: (r) => [r.between(0, 400), r.between(0.9, 22)], oracle: diffractionMtf },
  mtfCurve: { n: 40, interp: 10, cases: (r, i) => [i === 0 ? [] : Array.from({ length: r.int(1, 183) }, () => r.between(-0.05, 0.05)), r.between(20, 200), r.between(1, 16)], oracle: mtfCurve },
  spotStats: { n: 60, cases: (r, i) => [spots(r, i === 0 ? 0 : r.int(1, 183))], oracle: spotStats },
  statsAt: { n: 60, cases: (r, i) => [spots(r, i === 0 ? 0 : r.int(1, 183)), r.between(-2, 2)], oracle: statsAt },
  bestShift: { n: 60, cases: (r, i) => [Array.from({ length: i === 0 ? 0 : 3 }, () => spots(r, r.chance(0.15) ? 1 : r.int(2, 183)))], oracle: bestShift },
  chiefAt: { n: 80, cases: (r, i) => { const s = solvable(r, i); return [s.sys, s.params, s.focus, r.chance(0.15) ? r.between(1, 3) : r.between(0, 1)]; }, oracle: (sys, p, focus, f) => chiefAt(solve(sys, p, focus), f) },
  spotField: { n: 24, interp: 4, cases: (r, i) => { const s = solvable(r, i); return [s.sys, s.params, s.focus, r.pick([0, 0.7, 1]), r.pick(WAVES)]; }, oracle: (sys, p, focus, f, waves) => fieldOf(spotField(solve(sys, p, focus), f, waves)) },
  spotReport: { n: 6, interp: 1, cases: (r, i) => { const s = solvable(r, i); return [s.sys, s.params, s.focus, r.pick(WAVES), r.between(40, 150)]; }, oracle: (sys, p, focus, waves, nuMax) => spotReport(solve(sys, p, focus), waves, nuMax) },
  fan: { n: 24, interp: 6, cases: (r, i) => { const s = solvable(r, i); return [s.sys, s.params, s.focus, r.pick([0, 0.7, 1]), r.int(0, 2), r.chance(0.5)]; }, oracle: (sys, p, focus, f, w, sagittal) => fan(solve(sys, p, focus), f, w, sagittal) },
  lsa: { n: 24, interp: 6, cases: (r, i) => { const s = solvable(r, i); return [s.sys, s.params, s.focus, r.int(0, 2)]; }, oracle: (sys, p, focus, w) => lsa(solve(sys, p, focus), w) },
  curvature: { n: 16, interp: 4, cases: (r, i) => { const s = solvable(r, i); return [s.sys, s.params, s.focus]; }, oracle: (sys, p, focus) => curvature(solve(sys, p, focus)) },
};
