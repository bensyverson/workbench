import { aimedRay, atPlane } from "./trace.js";
import { setup, configAt, pupilGrid, FIELDS, LAMBDA_MM } from "./setup.js";

export const MTF_STEPS = 41;

export function stopped(sys, rs) {
  return { surf: sys.surf, stopI: sys.stopI, rs };
}

export function rayEnd(r) {
  return { x: r.x ?? 0, y: r.y ?? 0, z: r.z ?? 0, dx: r.dx ?? 0, dy: r.dy ?? 0, dz: r.dz ?? 0 };
}

export function chiefOn(lens, S, f) {
  const r = aimedRay(lens, 1, configAt(S, f), 0, 0);
  if (r == null) return null;
  if (!r.ok || r.blocked) return null;
  return atPlane(rayEnd(r), S.zImg);
}

export function chiefAt(sys, params, focus, f) {
  const S = setup(sys, params, focus);
  return chiefOn(stopped(sys, S.rs), S, f);
}

function fieldSpots(lens, S, f, waves) {
  const grid = pupilGrid(4);
  const cfg = configAt(S, f);
  const raw = [];
  let passedD = 0;
  let hasD = false;
  for (const w of waves) {
    if (w === 1) hasD = true;
    for (const g of grid) {
      const r = aimedRay(lens, w, cfg, g[0], g[1]);
      if (r == null) continue;
      if (!r.ok || r.blocked) continue;
      const end = rayEnd(r);
      const at = atPlane(end, S.zImg);
      raw.push({ w, x: at[0], y: at[1], sx: end.dx / end.dz, sy: end.dy / end.dz });
      if (w === 1) passedD++;
    }
  }
  const ref = chiefOn(lens, S, f);
  let sumX = 0;
  let sumY = 0;
  for (const p of raw) {
    sumX += p.x;
    sumY += p.y;
  }
  const cx = raw.length === 0 ? 0 : sumX / raw.length;
  const cy = raw.length === 0 ? 0 : sumY / raw.length;
  let rx = cx;
  let ry = cy;
  if (ref != null) {
    rx = ref[0];
    ry = ref[1];
  }
  const total = grid.length * (hasD ? 1 : waves.length);
  const passed = hasD ? passedD : raw.length / waves.length;
  const pts = [];
  for (const p of raw) pts.push({ w: p.w, x: p.x - rx, y: p.y - ry, sx: p.sx, sy: p.sy });
  return { pts, cx: cx - rx, cy: cy - ry, vign: total === 0 ? 0 : passed / total };
}

export function spotField(sys, params, focus, f, waves) {
  const S = setup(sys, params, focus);
  return fieldSpots(stopped(sys, S.rs), S, f, waves);
}

export function spotStats(pts) {
  if (pts.length === 0) return { rms: 0, geo: 0 };
  let sumX = 0;
  let sumY = 0;
  for (const p of pts) {
    sumX += p.x;
    sumY += p.y;
  }
  const cx = sumX / pts.length;
  const cy = sumY / pts.length;
  let sum = 0;
  let geo = 0;
  for (const p of pts) {
    const d2 = (p.x - cx) ** 2 + (p.y - cy) ** 2;
    sum += d2;
    if (d2 > geo) geo = d2;
  }
  return { rms: 1000 * Math.sqrt(sum / pts.length), geo: 1000 * Math.sqrt(geo) };
}

export function bestShift(sets) {
  let num = 0;
  let den = 0;
  for (const pts of sets) {
    if (pts.length < 2) continue;
    const n = pts.length;
    let ax = 0;
    let ay = 0;
    let asx = 0;
    let asy = 0;
    for (const p of pts) {
      ax += p.x;
      ay += p.y;
      asx += p.sx;
      asy += p.sy;
    }
    const mx = ax / n;
    const my = ay / n;
    const msx = asx / n;
    const msy = asy / n;
    for (const p of pts) {
      num += (p.x - mx) * (p.sx - msx) + (p.y - my) * (p.sy - msy);
      den += (p.sx - msx) ** 2 + (p.sy - msy) ** 2;
    }
  }
  return den < 1e-18 ? 0 : -num / den;
}

export function statsAt(pts, shift) {
  const moved = [];
  for (const p of pts) moved.push({ w: p.w, x: p.x + shift * p.sx, y: p.y + shift * p.sy, sx: p.sx, sy: p.sy });
  return spotStats(moved);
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
  const lens = stopped(sys, S.rs);
  const fields = [];
  const stats = [];
  const sets = [];
  const mtf = [];
  for (const f of FIELDS) {
    const x = fieldSpots(lens, S, f, waves);
    fields.push({ f, pts: x.pts, cx: x.cx, cy: x.cy, vign: x.vign });
    stats.push(spotStats(x.pts));
    sets.push(x.pts);
    const ys = [];
    const xs = [];
    for (const p of x.pts) {
      ys.push(p.y);
      xs.push(p.x);
    }
    mtf.push({ field: f, dir: 0, v: mtfCurve(ys, nuMax, S.fEff) });
    mtf.push({ field: f, dir: 1, v: mtfCurve(xs, nuMax, S.fEff) });
  }
  const diffraction = [];
  for (let k = 0; k < MTF_STEPS; k++) diffraction.push(diffractionMtf((nuMax * k) / (MTF_STEPS - 1), S.fEff));
  return { fields, stats, shift: bestShift(sets), mtf, diffraction };
}

function reportField(x, f) {
  return { f, pts: x.pts, cx: x.cx, cy: x.cy, vign: x.vign };
}

function mtfOf(pts, field, dir, nuMax, nEff) {
  const e = [];
  for (const p of pts) e.push(dir === 0 ? p.y : p.x);
  return { field, dir, v: mtfCurve(e, nuMax, nEff) };
}

// For the proposed signature only: a list built at run time may leave in a record field, not inside a list's item, so the
// three fields and six curves are record fields here.
export function spotReportRecords(sys, params, focus, waves, nuMax) {
  const S = setup(sys, params, focus);
  const lens = stopped(sys, S.rs);
  const f0 = FIELDS[0];
  const f1 = FIELDS[1];
  const f2 = FIELDS[2];
  const a = fieldSpots(lens, S, f0, waves);
  const b = fieldSpots(lens, S, f1, waves);
  const c = fieldSpots(lens, S, f2, waves);
  const diffraction = [];
  for (let k = 0; k < MTF_STEPS; k++) diffraction.push(diffractionMtf((nuMax * k) / (MTF_STEPS - 1), S.fEff));
  return {
    fields: { a: reportField(a, f0), b: reportField(b, f1), c: reportField(c, f2) },
    stats: [spotStats(a.pts), spotStats(b.pts), spotStats(c.pts)],
    shift: bestShift([a.pts, b.pts, c.pts]),
    mtf: {
      m0: mtfOf(a.pts, f0, 0, nuMax, S.fEff), m1: mtfOf(a.pts, f0, 1, nuMax, S.fEff),
      m2: mtfOf(b.pts, f1, 0, nuMax, S.fEff), m3: mtfOf(b.pts, f1, 1, nuMax, S.fEff),
      m4: mtfOf(c.pts, f2, 0, nuMax, S.fEff), m5: mtfOf(c.pts, f2, 1, nuMax, S.fEff),
    },
    diffraction,
  };
}
