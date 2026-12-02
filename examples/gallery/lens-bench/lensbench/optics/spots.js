// Spot diagrams, their statistics, the best focus, and the geometric MTF.
import { aimedRay, atPlane } from "./trace.js";
import { FIELDS, LAMBDA_MM, pupilGrid } from "./setup.js";

const GRID = pupilGrid(4);
export const COARSE = pupilGrid(2);
export const MTF_STEPS = 41;

/** The d-line chief ray's place on the image plane for a field fraction, or null when it is lost. */
export function chiefAt(S, f, zPlane = S.zImg) {
  const r = aimedRay(S.sys, 1, S.cfg(f), 0, 0);
  return r !== null && r.ok && !r.blocked ? atPlane(r, zPlane) : null;
}

/** One field point's rays through a hexagonal pupil, for each wavelength in `waves`: places relative to the chief ray, and slopes. */
export function spotField(S, f, waves, grid = GRID) {
  const cfg = S.cfg(f);
  const raw = [];
  let passedD = 0;
  for (const w of waves) {
    for (const [px, py] of grid) {
      const r = aimedRay(S.sys, w, cfg, px, py);
      if (r === null || !r.ok || r.blocked) continue;
      const [x, y] = atPlane(r, S.zImg);
      raw.push({ w, x, y, sx: r.dx / r.dz, sy: r.dy / r.dz });
      if (w === 1) passedD++;
    }
  }
  const ref = chiefAt(S, f);
  const cx = raw.length === 0 ? 0 : raw.reduce((a, p) => a + p.x, 0) / raw.length;
  const cy = raw.length === 0 ? 0 : raw.reduce((a, p) => a + p.y, 0) / raw.length;
  const rx = ref === null ? cx : ref[0];
  const ry = ref === null ? cy : ref[1];
  const total = grid.length * (waves.includes(1) ? 1 : waves.length);
  const passed = waves.includes(1) ? passedD : raw.length / waves.length;
  return { pts: raw.map((p) => ({ ...p, x: p.x - rx, y: p.y - ry })), cx: cx - rx, cy: cy - ry, vign: total === 0 ? 0 : passed / total };
}

/** RMS and geometric radius about the centroid, in micrometers. */
export function spotStats(pts) {
  if (pts.length === 0) return { rms: 0, geo: 0 };
  const cx = pts.reduce((a, p) => a + p.x, 0) / pts.length;
  const cy = pts.reduce((a, p) => a + p.y, 0) / pts.length;
  let sum = 0;
  let geo = 0;
  for (const p of pts) {
    const d2 = (p.x - cx) ** 2 + (p.y - cy) ** 2;
    sum += d2;
    if (d2 > geo) geo = d2;
  }
  return { rms: 1000 * Math.sqrt(sum / pts.length), geo: 1000 * Math.sqrt(geo) };
}

/**
 * How far to move the image plane from where these spots were taken to minimize the RMS over every field together.
 * Past the last surface a ray is straight, so the spot's size is quadratic in the shift and the minimum is exact.
 */
export function bestShift(sets) {
  let num = 0;
  let den = 0;
  for (const pts of sets) {
    if (pts.length < 2) continue;
    const n = pts.length;
    const m = (k) => pts.reduce((a, p) => a + p[k], 0) / n;
    const mx = m("x"), my = m("y"), msx = m("sx"), msy = m("sy");
    for (const p of pts) {
      num += (p.x - mx) * (p.sx - msx) + (p.y - my) * (p.sy - msy);
      den += (p.sx - msx) ** 2 + (p.sy - msy) ** 2;
    }
  }
  return den < 1e-18 ? 0 : -num / den;
}

/** The spots' RMS in micrometers after moving the image plane by `shift` mm (a ray is straight past the last surface). */
export function statsAt(pts, shift) {
  return spotStats(pts.map((p) => ({ x: p.x + shift * p.sx, y: p.y + shift * p.sy })));
}

/** Diffraction-limited MTF of a circular pupil at spatial frequency nu (cycles/mm) and working f-number n. */
export function diffractionMtf(nu, n) {
  const x = nu * LAMBDA_MM * n;
  return x >= 1 ? 0 : (2 / Math.PI) * (Math.acos(x) - x * Math.sqrt(1 - x * x));
}

/** Geometric MTF of the spots' offsets `e` (mm) at the frequencies, times the diffraction limit: an estimate, not a wave-optics MTF. */
export function mtfCurve(e, nuMax, nEff) {
  const out = [];
  for (let k = 0; k < MTF_STEPS; k++) {
    const nu = (nuMax * k) / (MTF_STEPS - 1);
    let c = 0;
    let s = 0;
    for (const v of e) {
      c += Math.cos(2 * Math.PI * nu * v);
      s += Math.sin(2 * Math.PI * nu * v);
    }
    out.push(e.length === 0 ? 0 : (Math.hypot(c, s) / e.length) * diffractionMtf(nu, nEff));
  }
  return out;
}

/** Everything the spot and MTF views show: per field the points, the statistics and the two MTF curves. */
export function spotReport(S, waves, nuMax) {
  const fields = FIELDS.map((f) => ({ f, ...spotField(S, f, waves) }));
  const stats = fields.map((x) => spotStats(x.pts));
  return {
    fields,
    stats,
    shift: bestShift(fields.map((x) => x.pts)),
    mtf: fields.flatMap((x) => [
      { field: x.f, dir: 0, v: mtfCurve(x.pts.map((p) => p.y), nuMax, S.fEff) },
      { field: x.f, dir: 1, v: mtfCurve(x.pts.map((p) => p.x), nuMax, S.fEff) },
    ]),
    diffraction: Array.from({ length: MTF_STEPS }, (_, k) => diffractionMtf((nuMax * k) / (MTF_STEPS - 1), S.fEff)),
  };
}
