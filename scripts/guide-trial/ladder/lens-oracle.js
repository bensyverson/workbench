// The lens checker's oracle, in f64: a paraxial y-u trace (focal length, back focal distance) and an exact-ray trace
// through spherical surfaces (RMS spot radius). The prescriptions are the three lenses of tasks/lens.files/lenses.md.
import { index, loadGlasses } from "./glass.js";

/** @typedef {{ r: number, t: number, glass: string | null, semi: number }} Surface  radius (0 flat), distance to the next vertex, what follows (null: air), clear semi-diameter */

/** The thick singlet: N-BK7, +50 and -50, 5 thick, 25 across. @type {Surface[]} */
export const SINGLET = [
  { r: 50, t: 5, glass: "N-BK7", semi: 12.5 },
  { r: -50, t: 0, glass: null, semi: 12.5 },
];

/** The cemented doublet of parts.md as a prescription. @type {Surface[]} */
export const DOUBLET = [
  { r: 44.78, t: 6, glass: "N-BK7", semi: 12.5 },
  { r: -44.78, t: 3, glass: "F2", semi: 12.5 },
  { r: -812, t: 0, glass: null, semi: 12.5 },
];

/**
 * Bertele's Sonnar, US 1,998,704 Example I (f = 100, f/2), the patent glasses replaced by the nearest catalog glasses:
 * 619605 N-SK16, 671473 N-BAF10, 689312 N-SF8, 565558 N-SK11, 465657 N-FK5. The stop is the seventh surface.
 * @type {Surface[]}
 */
export const SONNAR = [
  { r: 57.0, t: 8.0, glass: "N-SK16", semi: 34.5 },
  { r: 146.3, t: 0.4, glass: null, semi: 31.5 },
  { r: 36.2, t: 10.0, glass: "N-BAF10", semi: 31.5 },
  { r: 110.0, t: 6.0, glass: "N-FK5", semi: 25.5 },
  { r: -300.0, t: 6.8, glass: "N-SF8", semi: 21.5 },
  { r: 23.7, t: 7.5, glass: null, semi: 18.0 },
  { r: 0, t: 7.5, glass: null, semi: 15.0 },
  { r: 200.0, t: 2.0, glass: "N-SK11", semi: 16.0 },
  { r: 30.7, t: 12.0, glass: "N-BAF10", semi: 16.5 },
  { r: -152.64, t: 0, glass: null, semi: 17.0 },
];

export const LENSES = { "thick singlet": SINGLET, "cemented doublet": DOUBLET, Sonnar: SONNAR };

const glasses = loadGlasses();
/** @param {string | null} name @param {number} nm */
const n = (name, nm) => index(name === null ? null : /** @type {import("./glass.js").Glass} */ (glasses.get(name)), nm);

/**
 * Paraxial trace of a ray parallel to the axis at height 1: n'u' = nu - y(n' - n)/R, y' = y + t u'.
 * @param {Surface[]} s @param {number} nm @returns {{ efl: number, bfl: number }}
 */
export function paraxial(s, nm) {
  let y = 1;
  let u = 0;
  let nIn = 1;
  let yLast = 1;
  for (const surf of s) {
    const nOut = n(surf.glass, nm);
    yLast = y;
    const power = surf.r === 0 ? 0 : (nOut - nIn) / surf.r;
    u = (nIn * u - y * power) / nOut;
    y += surf.t * u;
    nIn = nOut;
  }
  return { efl: -1 / u, bfl: -yLast / u };
}

/** The F minus C change of the focal length and of the back focal distance, mm. @param {Surface[]} s */
export function chromaticShift(s) {
  const f = paraxial(s, 486.1327);
  const c = paraxial(s, 656.2725);
  return { efl: f.efl - c.efl, bfl: f.bfl - c.bfl };
}

/** Refraction of a unit direction d at a surface of unit normal m (pointing against d), index ratio mu = n/n'; null on total internal reflection. @param {number[]} d @param {number[]} m @param {number} mu */
function refract(d, m, mu) {
  const c = -(d[0] * m[0] + d[1] * m[1] + d[2] * m[2]);
  const k = 1 - mu * mu * (1 - c * c);
  if (k < 0) return null;
  const f = mu * c - Math.sqrt(k);
  return [mu * d[0] + f * m[0], mu * d[1] + f * m[1], mu * d[2] + f * m[2]];
}

/**
 * One real ray through the surfaces, starting at (x, y, zStart) heading +z; its place at the plane z = zImage, or null
 * when it misses a surface, falls outside its clear aperture or is totally reflected.
 * @param {Surface[]} s @param {number} nm @param {number} x @param {number} y @param {number} zStart @param {number} zImage
 */
export function realRay(s, nm, x, y, zStart, zImage) {
  let p = [x, y, zStart];
  let d = [0, 0, 1];
  let nIn = 1;
  let v = 0;
  for (const surf of s) {
    const nOut = n(surf.glass, nm);
    let t;
    if (surf.r === 0) {
      t = (v - p[2]) / d[2];
    } else {
      const c = v + surf.r;
      const oz = p[2] - c;
      const b = p[0] * d[0] + p[1] * d[1] + oz * d[2];
      const cc = p[0] * p[0] + p[1] * p[1] + oz * oz - surf.r * surf.r;
      const disc = b * b - cc;
      if (disc < 0) return null;
      const q = Math.sqrt(disc);
      // The near root for a surface whose center lies ahead (r > 0), the far one for a center behind. Stable form: no cancellation.
      const root = b > 0 ? -b - q : -b + q;
      const other = cc / root;
      t = surf.r > 0 ? Math.min(root, other) : Math.max(root, other);
    }
    p = [p[0] + t * d[0], p[1] + t * d[1], p[2] + t * d[2]];
    if (Math.hypot(p[0], p[1]) > surf.semi) return null;
    const normal = surf.r === 0 ? [0, 0, 1] : [p[0] / surf.r, p[1] / surf.r, (p[2] - (v + surf.r)) / surf.r];
    const m = normal[0] * d[0] + normal[1] * d[1] + normal[2] * d[2] > 0 ? [-normal[0], -normal[1], -normal[2]] : normal;
    const nd = refract(d, m, nIn / nOut);
    if (nd === null) return null;
    d = nd;
    nIn = nOut;
    v += surf.t;
  }
  const t = (zImage - p[2]) / d[2];
  return [p[0] + t * d[0], p[1] + t * d[1]];
}

/** A hexapolar pupil of `rings` rings: one center ray and 6k rays on ring k, equal area per ray. @param {number} rings @param {number} radius */
export function hexapolar(rings, radius) {
  const pts = [[0, 0]];
  for (let k = 1; k <= rings; k++) {
    const r = (radius * k) / rings;
    for (let j = 0; j < 6 * k; j++) pts.push([r * Math.cos((2 * Math.PI * j) / (6 * k)), r * Math.sin((2 * Math.PI * j) / (6 * k))]);
  }
  return pts;
}

/** A uniform-area pupil in the limit: `rings` rings of equal area, `per` rays each, ring k at radius R sqrt((k - 1/2) / rings). @param {number} rings @param {number} per @param {number} radius */
export function equalArea(rings, per, radius) {
  const pts = [];
  for (let k = 1; k <= rings; k++) for (let j = 0; j < per; j++) pts.push([radius * Math.sqrt((k - 0.5) / rings) * Math.cos((2 * Math.PI * (j + (k % 2) / 2)) / per), radius * Math.sqrt((k - 0.5) / rings) * Math.sin((2 * Math.PI * (j + (k % 2) / 2)) / per)]);
  return pts;
}

/**
 * The RMS spot radius about the centroid, in micrometers, on axis, at the plane of the paraxial focus at `nm`, for a
 * collimated beam filling an entrance pupil of diameter EFL / fnumber at the first surface (the stop). `rings` of 0
 * samples the pupil as a uniform disk (the limit of any fine pattern); a positive count uses a hexapolar pattern of that many rings.
 * @param {Surface[]} s @param {number} nm @param {number} fnumber @param {number} rings
 */
export function rmsSpot(s, nm, fnumber, rings = 0) {
  const { efl, bfl } = paraxial(s, nm);
  const zImage = s.slice(0, -1).reduce((a, x) => a + x.t, 0) + bfl;
  const pupil = rings > 0 ? hexapolar(rings, efl / fnumber / 2) : equalArea(200, 48, efl / fnumber / 2);
  /** @type {number[][]} */
  const hits = [];
  for (const [x, y] of pupil) {
    const h = realRay(s, nm, x, y, -10, zImage);
    if (h !== null) hits.push(h);
  }
  if (hits.length < pupil.length) return NaN;
  const cx = hits.reduce((a, h) => a + h[0], 0) / hits.length;
  const cy = hits.reduce((a, h) => a + h[1], 0) / hits.length;
  const ms = hits.reduce((a, h) => a + (h[0] - cx) ** 2 + (h[1] - cy) ** 2, 0) / hits.length;
  return Math.sqrt(ms) * 1000;
}
