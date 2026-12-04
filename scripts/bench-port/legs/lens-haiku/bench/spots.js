// Spot diagrams, their statistics, the best focus, and the geometric MTF. Bench port of spots.js.
import { aimedRay, planeHit } from "./trace.js";
import { setup, fieldConfig, pupilGrid, systemOf } from "./setup.js";

const FIELDS = [0, 0.7, 1];
const LAMBDA_MM = 5.876e-4;
const MTF_STEPS = 41;

// The d-line chief ray's place on the plane zPlane for a configured field. ok is false when it is lost.
export function chiefFlat(sysS, cfg, zPlane) {
  const ar = aimedRay(sysS, 1, cfg, 0, 0);
  if (!ar.found || !ar.ray.ok || ar.ray.blocked) return { ok: false, x: 0, y: 0 };
  const at = planeHit(ar.ray.x, ar.ray.y, ar.ray.z, ar.ray.dx, ar.ray.dy, ar.ray.dz, zPlane);
  return { ok: true, x: at[0], y: at[1] };
}

export function chiefAt(sys, params, focus, f) {
  const S = setup(sys, params, focus);
  const c = chiefFlat(systemOf(sys, S), fieldConfig(sys, params, focus, f), S.zImg);
  if (!c.ok) return null;
  return [c.x, c.y];
}

// One field point's rays through the pupil grid, for each wavelength in waves, relative to the chief ray.
function fieldFrom(sysS, S, cfg, f, waves, grid) {
  const raw = [];
  let passedD = 0;
  let hasD = false;
  for (const w of waves) {
    if (w === 1) hasD = true;
    for (const q of grid) {
      const ar = aimedRay(sysS, w, cfg, q[0], q[1]);
      if (!ar.found || !ar.ray.ok || ar.ray.blocked) continue;
      const at = planeHit(ar.ray.x, ar.ray.y, ar.ray.z, ar.ray.dx, ar.ray.dy, ar.ray.dz, S.zImg);
      raw.push({ w: w, x: at[0], y: at[1], sx: ar.ray.dx / ar.ray.dz, sy: ar.ray.dy / ar.ray.dz });
      if (w === 1) passedD++;
    }
  }
  const ref = chiefFlat(sysS, cfg, S.zImg);
  let sumX = 0;
  let sumY = 0;
  for (const p of raw) {
    sumX += p.x;
    sumY += p.y;
  }
  const cx = raw.length === 0 ? 0 : sumX / raw.length;
  const cy = raw.length === 0 ? 0 : sumY / raw.length;
  const rx = ref.ok ? ref.x : cx;
  const ry = ref.ok ? ref.y : cy;
  const total = grid.length * (hasD ? 1 : waves.length);
  const passed = hasD ? passedD : raw.length / waves.length;
  const pts = [];
  for (const p of raw) {
    pts.push({ w: p.w, x: p.x - rx, y: p.y - ry, sx: p.sx, sy: p.sy });
  }
  return { f: f, pts: pts, cx: cx - rx, cy: cy - ry, vign: total === 0 ? 0 : passed / total };
}

export function spotField(sys, params, focus, f, waves) {
  const S = setup(sys, params, focus);
  const fr = fieldFrom(systemOf(sys, S), S, fieldConfig(sys, params, focus, f), f, waves, pupilGrid(4));
  return { pts: fr.pts, cx: fr.cx, cy: fr.cy, vign: fr.vign };
}

export function spotStats(pts) {
  if (pts.length === 0) return { rms: 0, geo: 0 };
  const n = pts.length;
  let mx = 0;
  let my = 0;
  for (const p of pts) {
    mx += p.x;
    my += p.y;
  }
  mx = mx / n;
  my = my / n;
  let sum = 0;
  let geo = 0;
  for (const p of pts) {
    const d2 = (p.x - mx) ** 2 + (p.y - my) ** 2;
    sum += d2;
    if (d2 > geo) geo = d2;
  }
  return { rms: 1000 * Math.sqrt(sum / n), geo: 1000 * Math.sqrt(geo) };
}

export function bestShift(sets) {
  let num = 0;
  let den = 0;
  for (const pts of sets) {
    if (pts.length < 2) continue;
    const n = pts.length;
    let mx = 0;
    let my = 0;
    let msx = 0;
    let msy = 0;
    for (const p of pts) {
      mx += p.x;
      my += p.y;
      msx += p.sx;
      msy += p.sy;
    }
    mx = mx / n;
    my = my / n;
    msx = msx / n;
    msy = msy / n;
    for (const p of pts) {
      num += (p.x - mx) * (p.sx - msx) + (p.y - my) * (p.sy - msy);
      den += (p.sx - msx) ** 2 + (p.sy - msy) ** 2;
    }
  }
  return den < 1e-18 ? 0 : -num / den;
}

// The spots' RMS after moving the image plane by shift: each spot is moved along its slope (a ray is straight past the last surface).
export function statsAt(pts, shift) {
  if (pts.length === 0) return { rms: 0, geo: 0 };
  const n = pts.length;
  let mx = 0;
  let my = 0;
  for (const p of pts) {
    mx += p.x + shift * p.sx;
    my += p.y + shift * p.sy;
  }
  mx = mx / n;
  my = my / n;
  let sum = 0;
  let geo = 0;
  for (const p of pts) {
    const d2 = (p.x + shift * p.sx - mx) ** 2 + (p.y + shift * p.sy - my) ** 2;
    sum += d2;
    if (d2 > geo) geo = d2;
  }
  return { rms: 1000 * Math.sqrt(sum / n), geo: 1000 * Math.sqrt(geo) };
}

export function diffractionMtf(nu, n) {
  const x = nu * LAMBDA_MM * n;
  return x >= 1 ? 0 : (2 / Math.PI) * (Math.acos(x) - x * Math.sqrt(1 - x * x));
}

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

export function spotReport(sys, params, focus, waves, nuMax) {
  const S = setup(sys, params, focus);
  const sysS = systemOf(sys, S);
  const grid = pupilGrid(4);
  const fA = fieldFrom(sysS, S, fieldConfig(sys, params, focus, FIELDS[0]), FIELDS[0], waves, grid);
  const fB = fieldFrom(sysS, S, fieldConfig(sys, params, focus, FIELDS[1]), FIELDS[1], waves, grid);
  const fC = fieldFrom(sysS, S, fieldConfig(sys, params, focus, FIELDS[2]), FIELDS[2], waves, grid);
  const diffraction = [];
  for (let k = 0; k < MTF_STEPS; k++) {
    diffraction.push(diffractionMtf((nuMax * k) / (MTF_STEPS - 1), S.fEff));
  }
  return {
    f0: fA,
    f1: fB,
    f2: fC,
    stats: [spotStats(fA.pts), spotStats(fB.pts), spotStats(fC.pts)],
    shift: bestShift([fA.pts, fB.pts, fC.pts]),
    m00: mtfCurve(columnY(fA.pts), nuMax, S.fEff),
    m01: mtfCurve(columnX(fA.pts), nuMax, S.fEff),
    m10: mtfCurve(columnY(fB.pts), nuMax, S.fEff),
    m11: mtfCurve(columnX(fB.pts), nuMax, S.fEff),
    m20: mtfCurve(columnY(fC.pts), nuMax, S.fEff),
    m21: mtfCurve(columnX(fC.pts), nuMax, S.fEff),
    diffraction: diffraction,
  };
}

function columnX(pts) {
  const out = [];
  for (const p of pts) out.push(p.x);
  return out;
}

function columnY(pts) {
  const out = [];
  for (const p of pts) out.push(p.y);
  return out;
}
