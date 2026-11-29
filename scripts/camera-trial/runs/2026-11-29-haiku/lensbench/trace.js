// Optics: paraxial (y-nu) trace and exact meridional ray trace. x runs along the axis from the
// first vertex toward the image, y is up, millimetres. A radius of 0 is a flat surface; a positive
// radius has its centre of curvature on the image side.
import { GLASSES } from "./glasses.js";

export function surfacesOf(record) {
  let x = 0, n = 1;
  return record.surface.map(([radius, o]) => {
    const after = o.glass === undefined ? 1 : GLASSES[o.glass].nd;
    // v2: the Abbe number of what follows the surface, 0 for air (it has no dispersion to speak of)
    const s = { radius, x, semi: o.semi, n, n2: after, v2: o.glass === undefined ? 0 : GLASSES[o.glass].vd, glass: o.glass, stop: o.stop === true, thickness: o.thickness ?? 0 };
    x += s.thickness;
    n = after;
    return s;
  });
}

// An object at infinity, entering at height 1: EFL, BFL, and the ray's height at the stop.
export function paraxial(surfaces) {
  let y = 1, nu = 0, stopY = 1;
  surfaces.forEach((s, i) => {
    if (s.stop) stopY = y;
    if (s.radius !== 0) nu -= y * (s.n2 - s.n) / s.radius;
    if (i < surfaces.length - 1) y += (nu / s.n2) * s.thickness;
  });
  const last = surfaces[surfaces.length - 1];
  const u = nu / last.n2;
  if (Math.abs(u) < 1e-9) return { focus: false, efl: 0, bfl: 0, stopY };
  return { focus: true, efl: -1 / u, bfl: -y / u, stopY };
}

// How far a surface bends along the axis at height y.
export function sag(radius, y) {
  if (radius === 0) return 0;
  const h = Math.min(Math.abs(y), Math.abs(radius));
  return radius - Math.sign(radius) * Math.sqrt(radius * radius - h * h);
}

function hit(s, p, d) {
  if (s.radius === 0) {
    const t = (s.x - p[0]) / d[0];
    return { p: [s.x, p[1] + t * d[1]], normal: [1, 0] };
  }
  const cx = s.x + s.radius;
  const ox = p[0] - cx, oy = p[1];
  const b = ox * d[0] + oy * d[1];
  const disc = b * b - (ox * ox + oy * oy - s.radius * s.radius);
  if (disc < 0) return null;
  const t = -b - Math.sign(s.radius) * Math.sqrt(disc);
  const q = [p[0] + t * d[0], p[1] + t * d[1]];
  return { p: q, normal: [(cx - q[0]) / s.radius, -q[1] / s.radius] };
}

// One ray from p in direction d. stopRadius null ignores every aperture (used to aim a ray).
// Gives the points reached, whether it got through, and its height on the stop.
export function traceRay(surfaces, p, d, stopRadius) {
  const points = [p];
  let stopHeight = null;
  for (const s of surfaces) {
    const h = hit(s, p, d);
    if (h === null) return { points, ok: false, stopHeight, p, d };
    p = h.p;
    points.push(p);
    if (s.stop) stopHeight = p[1];
    if (stopRadius !== null) {
      const limit = s.stop ? stopRadius : s.semi;
      if (Math.abs(p[1]) > limit * 1.002) return { points, ok: false, stopHeight, p, d };
    }
    const [nx, ny] = h.normal;
    const mu = s.n / s.n2;
    const ci = d[0] * nx + d[1] * ny;
    const k = 1 - mu * mu * (1 - ci * ci);
    if (k < 0) return { points, ok: false, stopHeight, p, d };
    const g = Math.sqrt(k) - mu * ci;
    d = [mu * d[0] + g * nx, mu * d[1] + g * ny];
  }
  return { points, ok: true, stopHeight, p, d };
}

// A fan from an object at infinity at `angle` degrees (above the axis, so its image is below),
// each ray aimed (by the secant method) to cross the stop at a fraction of the stop radius.
export function fan(surfaces, angle, stopRadius, startX, count) {
  const a = angle * Math.PI / 180;
  const d = [Math.cos(a), -Math.sin(a)];
  const stop = surfaces.find((s) => s.stop);
  const stopAt = (y0) => traceRay(surfaces, [startX, y0], d, null).stopHeight;
  const rays = [];
  for (let i = 0; i < count; i++) {
    const target = stopRadius * 0.98 * (2 * i / (count - 1) - 1);
    let y0 = target + (stop.x - startX) * Math.tan(a), y1 = y0 + 1;
    let f0 = stopAt(y0), f1 = stopAt(y1);
    for (let k = 0; k < 20 && f0 !== null && f1 !== null && Math.abs(f1 - target) > 1e-6 && f1 !== f0; k++) {
      const y2 = y1 + (target - f1) * (y1 - y0) / (f1 - f0);
      y0 = y1; f0 = f1; y1 = y2; f1 = stopAt(y1);
    }
    if (f1 === null || Math.abs(f1 - target) > 0.05) continue;
    rays.push(traceRay(surfaces, [startX, y1], d, stopRadius));
  }
  return rays;
}
