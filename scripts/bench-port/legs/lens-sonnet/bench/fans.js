import { aimedRay, atPlane } from "./trace.js";
import { setup, configAt } from "./setup.js";
import { chiefOn, stopped, rayEnd } from "./spots.js";

const FAN = 41;
const LSA_STEPS = 21;
const CURV_STEPS = 11;
const DP = 0.05;

export function fan(sys, params, focus, f, w, sagittal) {
  const S = setup(sys, params, focus);
  const lens = stopped(sys, S.rs);
  const ref = chiefOn(lens, S, f);
  const out = [];
  if (ref == null) {
    return out;
  }
  for (let k = 0; k < FAN; k++) {
    const p = -1 + (2 * k) / (FAN - 1);
    const r = aimedRay(lens, w, configAt(S, f), sagittal ? p : 0, sagittal ? 0 : p);
    if (r == null) continue;
    if (!r.ok || r.blocked) continue;
    const at = atPlane(rayEnd(r), S.zImg);
    out.push([p * lens.rs, sagittal ? at[0] - ref[0] : at[1] - ref[1]]);
  }
  return out;
}

export function lsa(sys, params, focus, w) {
  const S = setup(sys, params, focus);
  const lens = stopped(sys, S.rs);
  const out = [];
  for (let k = 0; k < LSA_STEPS; k++) {
    const h = Math.max(k / (LSA_STEPS - 1), 0.02);
    const r = aimedRay(lens, w, configAt(S, 0), 0, h);
    if (r == null) continue;
    if (!r.ok || r.blocked) continue;
    const e = rayEnd(r);
    if (Math.abs(e.dy) < 1e-12) continue;
    out.push([e.z - (e.y / e.dy) * e.dz - S.fo.imgZ[1], h * lens.rs]);
  }
  return out;
}

function aimedEnd(lens, cfg, px, py) {
  const r = aimedRay(lens, 1, cfg, px, py);
  if (r == null) return null;
  if (!r.ok || r.blocked) return null;
  return rayEnd(r);
}

function focusT(r, c, mc) {
  const mr = r.dy / r.dz;
  return Math.abs(mc - mr) < 1e-12 ? NaN : (r.y - c.y - mr * r.z + mc * c.z) / (mc - mr);
}

export function curvature(sys, params, focus) {
  const S = setup(sys, params, focus);
  const lens = stopped(sys, S.rs);
  const out = [];
  for (let k = 0; k < CURV_STEPS; k++) {
    const f = k / (CURV_STEPS - 1);
    const cfg = configAt(S, f);
    const c = aimedEnd(lens, cfg, 0, 0);
    const up = aimedEnd(lens, cfg, 0, DP);
    const dn = aimedEnd(lens, cfg, 0, -DP);
    const sg = aimedEnd(lens, cfg, DP, 0);
    if (c == null || up == null || dn == null || sg == null) {
      out.push({ f, h: 0, t: 0, s: 0, dist: 0, ok: false });
      continue;
    }
    const mc = c.dy / c.dz;
    const zt = (focusT(up, c, mc) + focusT(dn, c, mc)) / 2;
    const zs = sg.z - sg.x / (sg.dx / sg.dz);
    const h = Math.abs(atPlane(c, S.zImg)[1]);
    const ideal = f * S.half;
    const bad = !Number.isFinite(zt) || !Number.isFinite(zs);
    out.push({ f, h, t: bad ? 0 : zt - S.fo.imgZ[1], s: bad ? 0 : zs - S.fo.imgZ[1], dist: ideal === 0 ? 0 : ((h - ideal) / ideal) * 100, ok: !bad });
  }
  return out;
}
