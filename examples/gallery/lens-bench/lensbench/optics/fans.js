// Ray fans, longitudinal spherical aberration, field curvature and distortion.
import { aimedRay, atPlane } from "./trace.js";
import { chiefAt } from "./spots.js";

const FAN = 41;
const LSA_STEPS = 21;
const CURV_STEPS = 11;

/** Transverse aberration across the pupil for one field point and wavelength: [[pupil height mm, error mm], ...]. */
export function fan(S, f, w, sagittal) {
  const ref = chiefAt(S, f);
  if (ref === null) return [];
  const out = [];
  for (let k = 0; k < FAN; k++) {
    const p = -1 + (2 * k) / (FAN - 1);
    const r = aimedRay(S.sys, w, S.cfg(f), sagittal ? p : 0, sagittal ? 0 : p);
    if (r === null || !r.ok || r.blocked) continue;
    const at = atPlane(r, S.zImg);
    out.push([p * S.sys.rs, sagittal ? at[0] - ref[0] : at[1] - ref[1]]);
  }
  return out;
}

/** Longitudinal spherical aberration for a wavelength: where the ray at pupil height h crosses the axis, from the d paraxial focus. */
export function lsa(S, w) {
  const out = [];
  for (let k = 0; k < LSA_STEPS; k++) {
    const h = Math.max(k / (LSA_STEPS - 1), 0.02);
    const r = aimedRay(S.sys, w, S.cfg(0), 0, h);
    if (r === null || !r.ok || r.blocked || Math.abs(r.dy) < 1e-12) continue;
    out.push([r.z - (r.y / r.dy) * r.dz - S.fo.imgZ[1], h * S.sys.rs]);
  }
  return out;
}

const DP = 0.05;   // the pupil fraction a neighbor of the chief ray is offset by, to find a focus

/** Per field point, from the center to the corner: image height, tangential and sagittal focus from the d paraxial focus, and distortion in percent. */
export function curvature(S) {
  const out = [];
  for (let k = 0; k < CURV_STEPS; k++) {
    const f = k / (CURV_STEPS - 1);
    const cfg = S.cfg(f);
    const c = aimedRay(S.sys, 1, cfg, 0, 0);
    const up = aimedRay(S.sys, 1, cfg, 0, DP);
    const dn = aimedRay(S.sys, 1, cfg, 0, -DP);
    const sg = aimedRay(S.sys, 1, cfg, DP, 0);
    const good = [c, up, dn, sg].every((r) => r !== null && r.ok && !r.blocked);
    if (!good) {
      out.push({ f, h: 0, t: 0, s: 0, dist: 0, ok: false });
      continue;
    }
    const mc = c.dy / c.dz;
    const focusT = (r) => {
      const mr = r.dy / r.dz;
      return Math.abs(mc - mr) < 1e-12 ? NaN : (r.y - c.y - mr * r.z + mc * c.z) / (mc - mr);
    };
    const zt = (focusT(up) + focusT(dn)) / 2;
    const zs = sg.z - sg.x / (sg.dx / sg.dz);
    const h = Math.abs(atPlane(c, S.zImg)[1]);
    const ideal = f * S.half;
    const bad = !Number.isFinite(zt) || !Number.isFinite(zs);
    out.push({ f, h, t: bad ? 0 : zt - S.fo.imgZ[1], s: bad ? 0 : zs - S.fo.imgZ[1], dist: ideal === 0 ? 0 : ((h - ideal) / ideal) * 100, ok: !bad });
  }
  return out;
}
