// The Sonnar of the ladder's lens task, as the arguments lens.bench takes. The prescription, the glass indices and the
// paraxial image plane are the lens task's oracle's (scripts/guide-trial/ladder), read and not copied.
import { index, loadGlasses } from "../guide-trial/ladder/glass.js";
import { paraxial, realRay, SONNAR } from "../guide-trial/ladder/lens-oracle.js";

export const WAVELENGTHS = [486.1, 587.6, 656.3];
export const FIELDS = [0, 5, 10, 20];
/** Rays start on a disk at z = -10 mm, wide enough to cover the first surface's clear aperture at every field. */
export const Z_START = -10;
export const RADIUS = 39;
/** The one sensor: the paraxial focus at this wavelength. */
export const SENSOR_NM = 587.6;

const glasses = loadGlasses();
const AIR = { b: [0, 0, 0], c: [0, 0, 0] };

/** The z of the image plane from the first vertex, mm. */
export function imageZ() {
  return SONNAR.slice(0, -1).reduce((a, s) => a + s.t, 0) + paraxial(SONNAR, SENSOR_NM).bfl;
}

/** The surfaces at `nm`, in the shape of lens.bench's `S64`: vertex z's summed in f64 from the first. @param {number} nm */
export function surfacesAt(nm) {
  let z = 0;
  return SONNAR.map((s) => {
    const g = s.glass === null ? null : /** @type {import("../guide-trial/ladder/glass.js").Glass} */ (glasses.get(s.glass));
    const medium = g === null ? AIR : { b: g.b, c: g.c };
    const out = { r: s.r, z, semi: s.semi, n: index(g, nm), ...medium };
    z += s.t;
    return out;
  });
}

/**
 * The lens's f-number at the sensor wavelength over every ray it passes on axis (the largest height that still arrives,
 * by bisection), and the Airy radius that gives, in micrometers.
 */
export function aperture() {
  const { efl } = paraxial(SONNAR, SENSOR_NM);
  const zi = imageZ();
  let lo = 0;
  let hi = SONNAR[0].semi;
  for (let k = 0; k < 60; k++) {
    const mid = (lo + hi) / 2;
    if (realRay(SONNAR, SENSOR_NM, 0, mid, Z_START, zi) === null) hi = mid;
    else lo = mid;
  }
  const fnumber = efl / (2 * lo);
  /** @param {number} n @param {number} nm */
  const airyUm = (n, nm) => 1.22 * (nm / 1000) * n;
  return { efl, entranceRadius: lo, fnumber, airyUm };
}
