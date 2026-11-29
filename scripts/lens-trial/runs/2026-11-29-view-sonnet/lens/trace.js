// Paraxial and meridional ray tracing. Optical coordinates here: z along the axis from the first
// vertex, h the height, up positive. The state's points are frame points [z, -h] (y grows downward).
import { GLASSES } from "./glasses.js";

const FAN = 7;      // rays per fan
const SAMPLES = 25; // points along one surface of an element's outline

export const surfacesOf = (record) => record.surface.map((c) => (Array.isArray(c) ? c[0] : c));
const indexOf = (s) => (s.stop || s.glass === "air" ? 1 : GLASSES[s.glass].nd);

function layout(record) {
  let z = 0;
  return surfacesOf(record).map((s, i) => {
    const out = { i, z, radius: s.radius ?? 0, semi: s.semi, n: indexOf(s), glass: s.stop ? "air" : s.glass, stop: s.stop === true, thickness: s.thickness };
    z += s.thickness ?? 0;
    return out;
  });
}

// Paraxial ray (y, u) at the first vertex, through every surface. u is the slope.
function paraxial(surfaces, y, u) {
  let n = 1;
  let yStop = 0;
  for (let i = 0; i < surfaces.length; i++) {
    const s = surfaces[i];
    if (i > 0) y += u * (s.z - surfaces[i - 1].z);
    if (s.stop) yStop = y;
    const power = s.radius === 0 ? 0 : (s.n - n) / s.radius;
    u = (n * u - y * power) / s.n;
    n = s.n;
  }
  return { y, u, yStop };
}

const sag = (radius, h) => (radius === 0 ? 0 : radius - Math.sign(radius) * Math.sqrt(Math.max(0, radius * radius - h * h)));

// One real surface: returns the new ray, or null when the ray misses or is totally reflected.
function refract(ray, s, n1) {
  let t;
  if (s.radius === 0) t = (s.z - ray.z) / ray.dz;
  else {
    const pz = ray.z - (s.z + s.radius);
    const b = ray.dz * pz + ray.dh * ray.h;
    const disc = b * b - (pz * pz + ray.h * ray.h - s.radius * s.radius);
    if (disc < 0) return null;
    t = -b - Math.sign(s.radius) * Math.sqrt(disc);
  }
  const z = ray.z + t * ray.dz;
  const h = ray.h + t * ray.dh;
  const nz = s.radius === 0 ? -1 : (z - s.z - s.radius) / s.radius;
  const nh = s.radius === 0 ? 0 : h / s.radius;
  const eta = n1 / s.n;
  const cos = -(nz * ray.dz + nh * ray.dh);
  const k = 1 - eta * eta * (1 - cos * cos);
  if (k < 0 || cos <= 0) return null;
  const m = eta * cos - Math.sqrt(k);
  return { z, h, dz: eta * ray.dz + m * nz, dh: eta * ray.dh + m * nh };
}

const startRay = (y0, slope, z0) => {
  const len = Math.hypot(1, slope);
  return { z: z0, h: y0 + slope * z0, dz: 1 / len, dh: slope / len };
};

// The height at which a real ray crosses the stop, or null.
function heightAtStop(surfaces, y0, slope, z0) {
  let ray = startRay(y0, slope, z0);
  let n = 1;
  for (const s of surfaces) {
    ray = refract(ray, s, n);
    if (ray === null) return null;
    if (s.stop) return ray.h;
    n = s.n;
  }
  return null;
}

// The entry height whose real ray crosses the stop at `target` (secant), from a paraxial guess.
function aim(surfaces, guess, slope, z0, target) {
  let a = guess, fa = heightAtStop(surfaces, a, slope, z0);
  let b = guess + 0.1, fb = heightAtStop(surfaces, b, slope, z0);
  for (let k = 0; k < 20; k++) {
    if (fa === null || fb === null || fa === fb) return guess;
    if (Math.abs(fb - target) < 1e-7) return b;
    const c = b - (fb - target) * (b - a) / (fb - fa);
    a = b; fa = fb; b = c; fb = heightAtStop(surfaces, b, slope, z0);
  }
  return fb !== null && Math.abs(fb - target) < 1e-3 ? b : guess;
}

// A ray from z0 to the image plane. It ends early, "blocked", where it misses or is clipped.
function traceRay(surfaces, y0, slope, z0, stopRadius, imageZ) {
  let ray = startRay(y0, slope, z0);
  const points = [[ray.z, -ray.h]];
  let n = 1;
  for (const s of surfaces) {
    const next = refract(ray, s, n);
    if (next === null) return { points, blocked: true, height: 0 };
    ray = next;
    points.push([ray.z, -ray.h]);
    const limit = s.stop ? stopRadius : s.semi;
    if (Math.abs(ray.h) > limit + 1e-3) return { points, blocked: true, height: 0 };
    n = s.n;
  }
  const h = ray.h + ray.dh * (imageZ - ray.z) / ray.dz;
  points.push([imageZ, -h]);
  return { points, blocked: false, height: h };
}

// An element in section: each face to its own semi-diameter, then a ground flat out to the element's
// edge. The edge is the larger semi-diameter, lowered to where the faces would otherwise cross.
function outline(front, back) {
  const face = (s, h) => s.z + sag(s.radius, Math.min(Math.abs(h), s.semi));
  let edge = Math.max(front.semi, back.semi);
  while (edge > 0.5 && face(front, edge) > face(back, edge) - 0.3) edge -= 0.25;
  const side = (s) => {
    const pts = [];
    for (let k = 0; k < SAMPLES; k++) {
      const h = edge * (2 * k / (SAMPLES - 1) - 1);
      pts.push([face(s, h), -h]);
    }
    return pts;
  };
  return [...side(front), ...side(back).reverse()];
}

// Everything the run's state holds, from one built Program and its params.
export function traceLens(record, params) {
  const surfaces = layout(record);
  const lensName = record.name;
  const format = record.format;
  const halfDiagonal = Math.hypot(format.width, format.height) / 2;
  const axial = paraxial(surfaces, 1, 0);
  const afocal = Math.abs(axial.u) < 1e-9;
  const efl = afocal ? 0 : -1 / axial.u;
  const last = surfaces[surfaces.length - 1];
  const bfl = afocal ? 0 : -axial.y / axial.u;
  const imageZ = last.z + (last.thickness ?? bfl);

  const stop = surfaces.find((s) => s.stop);
  const tilt = paraxial(surfaces, 0, 1).yStop;
  const perHeight = Math.abs(axial.yStop);
  const wanted = perHeight * Math.abs(efl) / (2 * params.fnumber);
  const stopRadius = afocal ? stop.semi : Math.min(wanted, stop.semi);
  const fNumber = stopRadius > 0 ? perHeight * Math.abs(efl) / (2 * stopRadius) : 0;

  const length = last.z;
  const z0 = -Math.max(20, 0.3 * length);
  const rays = [];
  let chiefHeight = 0;
  let chiefBlocked = true;
  for (const kind of ["axis", "field"]) {
    const slope = kind === "axis" ? 0 : -Math.tan(params.field * Math.PI / 180);
    for (let k = 0; k < FAN; k++) {
      const target = stopRadius * 0.995 * (2 * k / (FAN - 1) - 1);
      const guess = perHeight < 1e-9 ? 0 : (target - tilt * slope) / axial.yStop;
      const y0 = aim(surfaces, guess, slope, z0, target);
      const r = traceRay(surfaces, y0, slope, z0, stopRadius, imageZ);
      rays.push({ kind, blocked: r.blocked, points: r.points });
      if (kind === "field" && k === (FAN - 1) / 2) { chiefHeight = Math.abs(r.height); chiefBlocked = r.blocked; }
    }
  }

  const elements = [];
  const handles = [];
  surfaces.forEach((s, i) => {
    if (s.glass !== "air" && i + 1 < surfaces.length) elements.push({ glass: s.glass, nd: s.n, vd: GLASSES[s.glass].vd, outline: outline(s, surfaces[i + 1]) });
    if (s.stop || s.radius === 0) return;
    // Handles alternate above and below the axis so that close surfaces stay apart.
    const h = s.semi * 0.85 * (i % 2 === 0 ? 1 : -1);
    const dsag = Math.abs(1 - Math.abs(s.radius) / Math.sqrt(s.radius * s.radius - h * h));
    handles.push({
      surface: i + 1,
      radius: s.radius,
      at: [s.z + sag(s.radius, h), -h],
      // mm the handle moves per mm of radius; floored so a weak surface is not hair-triggered.
      axis: [-Math.max(dsag, 0.05), 0],
      to: "arg." + lensName + ".surface#" + i + ":0.radius",
    });
  });

  return {
    efl, bfl, afocal, imageZ,
    field: params.field,
    fNumber,
    fNumberAsked: params.fnumber,
    stopZ: stop.z,
    stopRadius,
    stopSemi: stop.semi,
    formatWidth: format.width,
    formatHeight: format.height,
    halfDiagonal,
    coverageAngle: afocal ? 0 : Math.atan(halfDiagonal / Math.abs(efl)) * 180 / Math.PI,
    chiefHeight,
    chiefBlocked,
    blockedRays: rays.filter((r) => r.blocked).length,
    elements, handles, rays,
  };
}
