// Optics of a rotationally symmetric lens in its meridional plane.
// z runs along the axis toward the image, h is height above the axis (mm).
// A radius is positive when the center of curvature is on the image side; none (or 0) is flat.
import { GLASSES } from "./glasses.js";

const indexOf = (glass) => (glass === undefined ? 1 : GLASSES[glass].nd);

// Surfaces with their vertex position z, radius (0 = flat) and the index after them.
export function layout(surfaces) {
  let z = 0;
  return surfaces.map((s) => {
    const out = { z, radius: s.radius ?? 0, n: indexOf(s.glass), glass: s.glass, size: s.semiDiameter, stop: s.stop === true };
    z += s.thickness ?? 0;
    return out;
  });
}

// Paraxial trace of (y, u) at the first vertex; returns the height at every surface and the final slope.
export function paraxial(lens, y0, u0) {
  let y = y0, u = u0, n = 1;
  const heights = [];
  for (let i = 0; i < lens.length; i++) {
    const s = lens[i];
    if (i > 0) y += u * (s.z - lens[i - 1].z);
    heights.push(y);
    const power = s.radius === 0 ? 0 : (s.n - n) / s.radius;
    u = (n * u - y * power) / s.n;
    n = s.n;
  }
  return { heights, u };
}

export function firstOrder(lens) {
  const { heights, u } = paraxial(lens, 1, 0);
  if (Math.abs(u) < 1e-9) return { afocal: true, efl: 0, bfl: 0 };
  return { afocal: false, efl: -1 / u, bfl: -heights[heights.length - 1] / u };
}

// Height of the surface's profile at h, measured along the axis from its vertex.
export function sag(radius, h) {
  if (radius === 0) return 0;
  const k = Math.min(Math.abs(h), Math.abs(radius) * 0.999);
  return Math.sign(radius) * (Math.abs(radius) - Math.sqrt(radius * radius - k * k));
}

// One real ray from (z, h) with unit direction (dz, dh) onto a surface: the hit, or null.
function hit(s, p) {
  if (s.radius === 0) {
    const t = (s.z - p.z) / p.dz;
    return { z: s.z, h: p.h + t * p.dh, nz: -1, nh: 0 };
  }
  const cz = s.z + s.radius;
  const oz = p.z - cz;
  const b = oz * p.dz + p.h * p.dh;
  const disc = b * b - (oz * oz + p.h * p.h - s.radius * s.radius);
  if (disc < 0) return null;
  // Of the two crossings of the sphere, the one on the vertex's side.
  const t1 = -b - Math.sqrt(disc), t2 = -b + Math.sqrt(disc);
  const t = Math.abs(p.z + t1 * p.dz - s.z) <= Math.abs(p.z + t2 * p.dz - s.z) ? t1 : t2;
  const z = p.z + t * p.dz, h = p.h + t * p.dh;
  return { z, h, nz: (z - cz) / s.radius, nh: h / s.radius };
}

function refract(p, at, n1, n2) {
  let nz = at.nz, nh = at.nh;
  if (p.dz * nz + p.dh * nh > 0) { nz = -nz; nh = -nh; }
  const cos = -(p.dz * nz + p.dh * nh);
  const eta = n1 / n2;
  const k = 1 - eta * eta * (1 - cos * cos);
  if (k < 0) return null;
  const m = eta * cos - Math.sqrt(k);
  return { z: at.z, h: at.h, dz: eta * p.dz + m * nz, dh: eta * p.dh + m * nh };
}

// A real ray through the lens. With clip, it ends where a rim or the stop blocks it.
export function traceRay(lens, start, stopRadius, clip) {
  let p = start, n = 1;
  const points = [[start.z, start.h]];
  const heights = [];
  for (const s of lens) {
    const at = hit(s, p);
    if (at === null) return { points, heights, ok: false, ray: p };
    points.push([at.z, at.h]);
    heights.push(at.h);
    const limit = s.stop ? Math.min(s.size, stopRadius) : s.size;
    if (clip && Math.abs(at.h) > limit * 1.001) return { points, heights, ok: false, ray: p };
    const next = refract(p, at, n, s.n);
    if (next === null) return { points, heights, ok: false, ray: p };
    p = next;
    n = s.n;
  }
  return { points, heights, ok: true, ray: p };
}

// The ray at field angle `angle` (radians) that starts at z0 and crosses the first vertex plane at height y0.
const rayFrom = (angle, z0, y0) => ({ z: z0, h: y0 - z0 * Math.tan(angle), dz: Math.cos(angle), dh: -Math.sin(angle) });

// Find the ray that meets the stop at height `target` (secant search on the real trace).
export function aim(lens, stopIndex, angle, z0, target, guess, step) {
  const miss = (y0) => {
    const r = traceRay(lens, rayFrom(angle, z0, y0), Infinity, false);
    return r.heights.length > stopIndex ? r.heights[stopIndex] - target : null;
  };
  let a = guess, fa = miss(a), b = guess + step, fb = miss(b);
  for (let i = 0; i < 20 && fa !== null && fb !== null && Math.abs(fb) > 1e-6 && fb !== fa; i++) {
    const c = b - (fb * (b - a)) / (fb - fa);
    a = b; fa = fb; b = c; fb = miss(b);
  }
  return rayFrom(angle, z0, fb !== null && Math.abs(fb) < 1e-3 ? b : guess);
}
