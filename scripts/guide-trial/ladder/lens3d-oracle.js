// Rung 3's oracle (design section 3): each lens of tasks/lens3d.files/lenses.md as glass elements built from its
// prescription, which element (and glass) holds a point, the seeded points the adapter's probe is asked about, and the
// element volumes. The prescriptions are lens-oracle.js's; a surface's z is its vertex plus `sag` (cad-oracle.js).
import { sag } from "./cad-oracle.js";
import { LENSES } from "./lens-oracle.js";
import { stream } from "./probe-spec.js";

/** Axial points sit this far either side of every surface vertex, mm. */
export const VERTEX_STEP = 0.05;
/** Off-axis points per lens. */
export const POINTS = 5000;
/** The off-axis points' z reach this far beyond an element's surfaces, so the neighbors and the air are asked about too, mm. */
export const PAD = 0.3;
/** Points within this of a surface are not compared (the leg's edge rule may differ at the surface), mm. */
export const SKIN = 0.01;
/** A lens passes 3.3 when this share of compared points differs. */
export const MISMATCH_BAR = 0.0005;
/** 3.4 volumes agree within this share. */
export const VOLUME_BAR = 0.01;
export const POINT_SEED = 12345;

/** @typedef {{ r: number, v: number, semi: number }} Face  a surface of an element: signed radius (0 flat), vertex z, clear radius */
/** @typedef {{ index: number, glass: string, front: Face, back: Face, rmin: number, rmax: number, zlo: number, zhi: number }} Element */
/** @typedef {{ name: string, key: string, elements: Element[], vertices: number[] }} Model */

/** @param {string} name */
export const keyOf = (name) => name.toLowerCase().replace(/\s+/g, "-");

/** @param {number} x */
const six = (x) => Number(x.toFixed(6));

/** The z of a face at height h from the axis; NaN where the sphere does not reach h. @param {Face} f @param {number} h */
export function faceZ(f, h) {
  if (f.r !== 0 && h > Math.abs(f.r)) return NaN;
  return f.v + sag(f.r, h);
}

/**
 * The elements of a prescription: one per surface that has glass behind it, up to the next surface, numbered from the front.
 * Each carries the table the probe spec prints: the smaller clear radius and the z range of the off-axis points.
 * @param {string} name @param {import("./lens-oracle.js").Surface[]} surfaces @returns {Model}
 */
export function modelOf(name, surfaces) {
  const vertices = [0];
  for (const s of surfaces) vertices.push(vertices[vertices.length - 1] + s.t);
  /** @type {Element[]} */
  const elements = [];
  surfaces.forEach((s, k) => {
    if (s.glass === null) return;
    const front = { r: s.r, v: vertices[k], semi: s.semi };
    const b = surfaces[k + 1];
    const back = { r: b.r, v: vertices[k + 1], semi: b.semi };
    const rmin = Math.min(front.semi, back.semi);
    const rmax = Math.max(front.semi, back.semi);
    const zlo = Math.min(faceZ(front, 0), faceZ(front, rmin)) - PAD;
    const zhi = Math.max(faceZ(back, 0), faceZ(back, rmin)) + PAD;
    elements.push({ index: elements.length + 1, glass: s.glass, front, back, rmin, rmax, zlo: six(zlo), zhi: six(zhi) });
  });
  return { name, key: keyOf(name), elements, vertices };
}

/** The three lenses. @param {Record<string, import("./lens-oracle.js").Surface[]>} [lenses] @returns {Model[]} */
export function models(lenses = LENSES) {
  return Object.entries(lenses).map(([name, s]) => modelOf(name, s));
}

/**
 * Which element holds a point: its index (0 for air) and glass, or index -1 where the clear apertures leave it undefined
 * (inside an element's surfaces but beyond its smaller clear radius, where an edge rule decides).
 * @param {Model} m @param {number} x @param {number} y @param {number} z @returns {{ index: number, glass: string | null }}
 */
export function membership(m, x, y, z) {
  const h = Math.hypot(x, y);
  let unknown = false;
  for (const e of m.elements) {
    const a = faceZ(e.front, h);
    const b = faceZ(e.back, h);
    if (Number.isNaN(a) || Number.isNaN(b) || z < a || z > b) continue;
    if (h <= e.rmin) return { index: e.index, glass: e.glass };
    unknown = true;
  }
  return { index: unknown ? -1 : 0, glass: null };
}

/** The label the probe prints for a point: `<index>:<glass>` or `air`. @param {{ index: number, glass: string | null }} k */
export const labelOf = (k) => (k.index > 0 ? `${k.index}:${k.glass}` : "air");

/** How far a point is from the nearest surface it lies within the aperture of, mm (surface gap over the slope's cosine). @param {Model} m @param {number} x @param {number} y @param {number} z */
export function surfaceDistance(m, x, y, z) {
  const h = Math.hypot(x, y);
  let best = Infinity;
  for (const e of m.elements) {
    if (h > e.rmin) continue;
    for (const f of [e.front, e.back]) {
      const zf = faceZ(f, h);
      if (Number.isNaN(zf)) continue;
      const slope = f.r === 0 ? 0 : h / Math.sqrt(f.r * f.r - h * h);
      best = Math.min(best, Math.abs(z - zf) / Math.sqrt(1 + slope * slope));
    }
  }
  return best;
}

/**
 * The axial points, ascending: either side of every surface vertex, and the middle of each element and each gap between
 * elements; each with the answer the oracle gives. @param {Model} m @returns {{ z: number, want: string }[]}
 */
export function axialPoints(m) {
  /** @type {number[]} */
  const zs = [];
  for (const v of m.vertices.slice(0, -1)) zs.push(v - VERTEX_STEP, v + VERTEX_STEP);
  // The last surface's vertex is the lens's end: a point just behind it too.
  const last = m.vertices[m.vertices.length - 1];
  zs.push(last - VERTEX_STEP, last + VERTEX_STEP);
  m.elements.forEach((e, i) => {
    zs.push((e.front.v + e.back.v) / 2);
    const next = m.elements[i + 1];
    if (next !== undefined && next.front.v > e.back.v + 1e-9) zs.push((e.back.v + next.front.v) / 2);
  });
  return [...new Set(zs.map(six))]
    .sort((a, b) => a - b)
    .map((z) => ({ z, want: labelOf(membership(m, 0, 0, z)) }));
}

/**
 * The seeded off-axis points of one lens: for each, one number picks the element, two the place in its smaller clear
 * aperture (radius sqrt(u) of it, angle 2 pi u) and one the z within the element's range. `x` starts at 12345 for each lens.
 * @param {Model} m @returns {number[][]}
 */
export function offAxisPoints(m) {
  const u = stream(POINT_SEED);
  return Array.from({ length: POINTS }, () => {
    const e = m.elements[Math.min(m.elements.length - 1, Math.floor(u() * m.elements.length))];
    const rho = e.rmin * Math.sqrt(u());
    const phi = 2 * Math.PI * u();
    return [rho * Math.cos(phi), rho * Math.sin(phi), e.zlo + u() * (e.zhi - e.zlo)];
  });
}

/**
 * An element's volume, mm3: the integral of its thickness over a disk, by Simpson's rule (20,000 panels). The edge rule
 * says how far out the glass goes: `min` stops at the smaller clear radius, `max` at the larger (thickness never below 0).
 * @param {Element} e @param {"min" | "max"} rule
 */
export function elementVolume(e, rule) {
  const edge = rule === "min" ? e.rmin : e.rmax;
  const n = 20000;
  const dh = edge / n;
  /** @param {number} h */
  const f = (h) => 2 * Math.PI * h * Math.max(0, faceZ(e.back, h) - faceZ(e.front, h));
  let s = f(0) + f(edge);
  for (let i = 1; i < n; i++) s += f(i * dh) * (i % 2 === 1 ? 4 : 2);
  return (s * dh) / 3;
}
