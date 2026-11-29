// The Lens Bench trial's own paraxial tracer, independent of any leg: a y-nu trace of a ray parallel to the axis
// through a sequence of spherical surfaces, giving the effective focal length and the back focal length. It is the
// checker's reference for a leg's reported EFL and BFL, and derives the prescriptions' semi-diameters (which the
// patents do not publish). Units are the prescription's (mm).

/** How close the traced EFL must be to a patent's published focal length (a fraction): the patents print f = 100. */
export const PUBLISHED_TOLERANCE = 0.01;

/**
 * One surface: `radius` (null is flat; positive has its center on the image side), `thickness` to the next surface
 * (null on the last), and `n`, the index of the medium after it.
 * @typedef {{ radius: number | null, thickness: number | null, n: number }} Surface
 */

/**
 * The paraxial trace of one ray from object space (index 1) through the surfaces.
 * @param {Surface[]} surfaces @param {number} y  the ray's height at the first surface @param {number} u  its angle there
 * @returns {{ heights: number[], nu: number }}  the height at each surface, and n·u after the last
 */
function ray(surfaces, y, u) {
  let n = 1;
  let nu = n * u;
  /** @type {number[]} */
  const heights = [];
  for (const s of surfaces) {
    heights.push(y);
    const power = s.radius === null ? 0 : (s.n - n) / s.radius;
    nu = nu - y * power;
    n = s.n;
    if (s.thickness !== null) y = y + (s.thickness * nu) / n;
  }
  return { heights, nu };
}

/**
 * The effective and back focal lengths of the surfaces, for an object at infinity; image space must be air (n = 1).
 * @param {Surface[]} surfaces
 * @returns {{ efl: number, bfl: number }}
 */
export function trace(surfaces) {
  const { heights, nu } = ray(surfaces, 1, 0);
  const last = /** @type {number} */ (heights.at(-1));
  return { efl: -1 / nu, bfl: -last / nu };
}

/**
 * A prescription file's surfaces as the tracer takes them.
 * @param {{ surfaces: Array<{ radius: number | null, thickness: number | null, glass: string }> }} p
 * @param {Record<string, { nd: number }>} glasses
 * @returns {Surface[]}
 */
export function surfacesOf(p, glasses) {
  return p.surfaces.map((s) => ({ radius: s.radius, thickness: s.thickness, n: s.glass === "air" ? 1 : glasses[s.glass].nd }));
}

/**
 * The derived semi-diameter of each surface: the axial marginal ray at the prescription's f-number plus the chief ray
 * at its field half-angle (through the stop's center), both paraxial, rounded up to 0.5 mm.
 * @param {{ fNumber: number, fieldHalfAngle: number, surfaces: Array<{ radius: number | null, thickness: number | null, glass: string, stop?: boolean }> }} p
 * @param {Record<string, { nd: number }>} glasses
 * @returns {number[]}
 */
export function semiDiameters(p, glasses) {
  const surfaces = surfacesOf(p, glasses);
  const { efl } = trace(surfaces);
  const stop = p.surfaces.findIndex((s) => s.stop);
  const marginal = ray(surfaces, efl / p.fNumber / 2, 0).heights;
  const tilt = ray(surfaces, 0, 1).heights, lift = ray(surfaces, 1, 0).heights;
  const a = Math.tan((p.fieldHalfAngle * Math.PI) / 180);
  const b = (-a * tilt[stop]) / lift[stop];
  return marginal.map((m, i) => Math.ceil((Math.abs(m) + Math.abs(a * tilt[i] + b * lift[i])) * 2) / 2);
}
