// A small optimizer over the radii: pattern search on a merit built from the person's ranked priorities.
import { buildSystem, geometryProblems } from "./geometry.js";
import { setup, FIELDS, WAVE_SETS } from "./setup.js";
import { spotField, bestShift, statsAt, COARSE } from "./spots.js";

const BAD = 1e9;

function evaluate(surface, catalog, params) {
  const sys = buildSystem(surface, catalog);
  if (sys.errors.length > 0 || sys.stopI < 0) return null;
  const S = setup(sys, params, 0);
  return S.ok ? { sys, S } : null;
}

/**
 * Scales every radius together until the focal length is back to `efl0` (a few passes: the focal length is nearly
 * proportional to the radii), then rounds them to 0.01 mm. The candidate is changed in place.
 */
function holdFocal(cand, catalog, params, efl0) {
  for (let k = 0; k < 4; k++) {
    const e = evaluate(cand, catalog, params);
    if (e === null) return;
    const f = efl0 / e.S.fo.efl;
    if (Math.abs(f - 1) < 1e-6) break;
    for (const s of cand) if (s.radius !== 0) s.radius *= f;
  }
  for (const s of cand) s.radius = Math.round(s.radius * 100) / 100;
}

/** The merit of a prescription (lower is better): RMS spot at best focus, the focal length's drift, and the length to the image. */
function merit(surface, catalog, params, weights, waves, base) {
  const e = evaluate(surface, catalog, params);
  if (e === null) return BAD;
  const sets = FIELDS.map((f) => spotField(e.S, f, waves, COARSE).pts);
  if (sets.some((p) => p.length < 3)) return BAD;
  const shift = bestShift(sets);
  const rms = sets.reduce((a, pts) => a + statsAt(pts, shift).rms, 0) / sets.length;
  return weights.spot * (rms / base.rms)
    + weights.focal * 10 * (Math.abs(e.S.fo.efl - base.efl) / base.efl)
    + weights.length * (e.S.fo.imgZ[1] / base.length)
    + 50 * geometryProblems(surface).length;
}

/**
 * Improves the radii. A focal weight above zero holds the focal length (all radii scale together); zero lets it drift.
 * Returns { radii, before, after }, `radii` a list of [surface index, new radius]. `step(fraction)` is awaited between
 * slices so a page stays alive.
 */
export async function optimizeRadii(surface, catalog, params, weights, waveMode, step) {
  const waves = WAVE_SETS[waveMode] ?? WAVE_SETS.d;
  const start = evaluate(surface, catalog, params);
  if (start === null) throw new Error("the lens has no focus to hold (afocal or diverging), no stop, or an unknown glass: fix that first");
  const sets0 = FIELDS.map((f) => spotField(start.S, f, waves, COARSE).pts);
  const shift0 = bestShift(sets0);
  const base = {
    rms: Math.max(sets0.reduce((a, pts) => a + statsAt(pts, shift0).rms, 0) / sets0.length, 1),
    efl: start.S.fo.efl,
    length: Math.max(start.S.fo.imgZ[1], 1),
  };
  const solve = weights.focal > 0;
  let cur = surface.map((s) => ({ ...s }));
  let best = merit(cur, catalog, params, weights, waves, base);
  const before = best;
  const vars = cur.map((s, i) => i).filter((i) => cur[i].radius !== 0);
  const steps = vars.map((i) => Math.max(0.03 * Math.abs(cur[i].radius), 0.2));
  for (let pass = 0; pass < 80; pass++) {
    let improved = false;
    for (let v = 0; v < vars.length; v++) {
      const i = vars[v];
      for (const dir of [1, -1]) {
        const cand = cur.map((s) => ({ ...s }));
        cand[i].radius += dir * steps[v];
        if (solve) holdFocal(cand, catalog, params, base.efl);
        if (cand.some((s) => s.radius !== 0 && (Math.abs(s.radius) < s.size * 1.02 || Math.abs(s.radius) > 5000))) continue;
        const m = merit(cand, catalog, params, weights, waves, base);
        if (m < best - 1e-9) { best = m; cur = cand; improved = true; break; }
      }
      await step((pass + v / vars.length) / 80);
    }
    if (!improved) {
      for (let v = 0; v < steps.length; v++) steps[v] /= 2;
      if (steps.every((s) => s < 0.02)) break;
    }
  }
  const radii = cur.map((s, i) => [i, s.radius]).filter(([i, r]) => r !== surface[i].radius);
  return { radii, before, after: best };
}
