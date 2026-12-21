// The statistics of a fan of traced rays. No optics here: it reads the rows lens.bench's `fan` returns (thirteen numbers
// a ray: ox, oy, the f64 x, y, code, surface, the second f64 x, y, code, and the f32 x, y, code, surface; mm).

export const WIDTH = 13;

/** The nearest-rank percentile. @param {number[]} values @param {number} p */
export function percentile(values, p) {
  if (values.length === 0) throw new Error("no values to take a percentile of");
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.max(0, Math.ceil((p / 100) * sorted.length) - 1)];
}

/** The RMS distance of points from their centroid, in the points' own unit. @param {number[][]} points */
export function rmsRadius(points) {
  if (points.length === 0) return NaN;
  const cx = points.reduce((a, p) => a + p[0], 0) / points.length;
  const cy = points.reduce((a, p) => a + p[1], 0) / points.length;
  return Math.sqrt(points.reduce((a, p) => a + (p[0] - cx) ** 2 + (p[1] - cy) ** 2, 0) / points.length);
}

/**
 * `worstUm` and the rest are the transverse f32 minus f64 difference of rays both bring to the image. A ray only one of
 * them brings there is `lost` (f64 only) or `gained` (f32 only); one both stop, but for another reason or at another
 * surface, is `otherReason`.
 * @param {number[]} flat
 */
export function fanStats(flat) {
  if (flat.length % WIDTH !== 0) throw new Error(`${flat.length} numbers are not rows of ${WIDTH}`);
  /** @type {number[]} */
  const errors = [];
  /** @type {number[]} */
  const floor = [];
  /** @type {number[][]} */
  const spot64 = [];
  /** @type {number[][]} */
  const spot32 = [];
  let lost = 0;
  let gained = 0;
  let otherReason = 0;
  let floorMismatch = 0;
  let worstRay = -1;
  let worst = -1;
  const rays = flat.length / WIDTH;
  for (let i = 0; i < rays; i++) {
    const [, , x, y, code, at, bx, by, bcode, hx, hy, hcode, hat] = flat.slice(i * WIDTH, (i + 1) * WIDTH);
    if (code !== bcode) floorMismatch++;
    else if (code === 0) floor.push(Math.hypot(bx - x, by - y) * 1000);
    if (code === 0 && hcode !== 0) lost++;
    else if (code !== 0 && hcode === 0) gained++;
    else if (code !== 0 && (code !== hcode || at !== hat)) otherReason++;
    else if (code === 0) {
      const e = Math.hypot(hx - x, hy - y) * 1000;
      errors.push(e);
      spot64.push([x, y]);
      spot32.push([hx, hy]);
      if (e > worst) [worst, worstRay] = [e, i];
    }
  }
  return {
    rays,
    compared: errors.length,
    lost,
    gained,
    otherReason,
    floorMismatch,
    medianUm: percentile(errors, 50),
    p99Um: percentile(errors, 99),
    worstUm: worst,
    worstRay,
    floorWorstUm: floor.length === 0 ? NaN : percentile(floor, 100),
    rms64Um: rmsRadius(spot64) * 1000,
    rms32Um: rmsRadius(spot32) * 1000,
  };
}
