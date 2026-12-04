// Ray fans, longitudinal spherical aberration, field curvature and distortion. Bench port of fans.js.
import { aimedRay, planeHit } from "./trace.js";
import { setup, fieldConfig, systemOf } from "./setup.js";
import { chiefFlat } from "./spots.js";

const FAN = 41;
const LSA_STEPS = 21;
const CURV_STEPS = 11;
const DP = 0.05;

export function fan(sys, params, focus, f, w, sagittal) {
  const S = setup(sys, params, focus);
  const sysS = systemOf(sys, S);
  const cfg = fieldConfig(sys, params, focus, f);
  const ref = chiefFlat(sysS, cfg, S.zImg);
  const out = [];
  if (!ref.ok) return out;
  for (let k = 0; k < FAN; k++) {
    const p = -1 + (2 * k) / (FAN - 1);
    const ar = aimedRay(sysS, w, cfg, sagittal ? p : 0, sagittal ? 0 : p);
    if (!ar.found || !ar.ray.ok || ar.ray.blocked) continue;
    const at = planeHit(ar.ray.x, ar.ray.y, ar.ray.z, ar.ray.dx, ar.ray.dy, ar.ray.dz, S.zImg);
    out.push([p * S.rs, sagittal ? at[0] - ref.x : at[1] - ref.y]);
  }
  return out;
}

export function lsa(sys, params, focus, w) {
  const S = setup(sys, params, focus);
  const sysS = systemOf(sys, S);
  const cfg = fieldConfig(sys, params, focus, 0);
  const out = [];
  for (let k = 0; k < LSA_STEPS; k++) {
    const h = Math.max(k / (LSA_STEPS - 1), 0.02);
    const ar = aimedRay(sysS, w, cfg, 0, h);
    if (!ar.found || !ar.ray.ok || ar.ray.blocked || Math.abs(ar.ray.dy) < 1e-12) continue;
    const r = ar.ray;
    out.push([r.z - (r.y / r.dy) * r.dz - S.fo.imgZ[1], h * S.rs]);
  }
  return out;
}

// The tangential focus from the chief ray c and a neighbor r, whose slope is mc against mr.
function focusT(r, c, mc) {
  const mr = r.dy / r.dz;
  if (Math.abs(mc - mr) < 1e-12) return NaN;
  return (r.y - c.y - mr * r.z + mc * c.z) / (mc - mr);
}

export function curvature(sys, params, focus) {
  const S = setup(sys, params, focus);
  const sysS = systemOf(sys, S);
  const out = [];
  for (let k = 0; k < CURV_STEPS; k++) {
    const f = k / (CURV_STEPS - 1);
    const cfg = fieldConfig(sys, params, focus, f);
    const c = aimedRay(sysS, 1, cfg, 0, 0);
    const up = aimedRay(sysS, 1, cfg, 0, DP);
    const dn = aimedRay(sysS, 1, cfg, 0, -DP);
    const sg = aimedRay(sysS, 1, cfg, DP, 0);
    const good = c.found && c.ray.ok && !c.ray.blocked && up.found && up.ray.ok && !up.ray.blocked && dn.found && dn.ray.ok && !dn.ray.blocked && sg.found && sg.ray.ok && !sg.ray.blocked;
    if (!good) {
      out.push({ f: f, h: 0, t: 0, s: 0, dist: 0, ok: false });
      continue;
    }
    const cr = c.ray;
    const mc = cr.dy / cr.dz;
    const zt = (focusT(up.ray, cr, mc) + focusT(dn.ray, cr, mc)) / 2;
    const sr = sg.ray;
    const zs = sr.z - sr.x / (sr.dx / sr.dz);
    const h = Math.abs(planeHit(cr.x, cr.y, cr.z, cr.dx, cr.dy, cr.dz, S.zImg)[1]);
    const ideal = f * S.half;
    const bad = !Number.isFinite(zt) || !Number.isFinite(zs);
    out.push({ f: f, h: h, t: bad ? 0 : zt - S.fo.imgZ[1], s: bad ? 0 : zs - S.fo.imgZ[1], dist: ideal === 0 ? 0 : ((h - ideal) / ideal) * 100, ok: !bad });
  }
  return out;
}
