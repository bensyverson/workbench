// The camera trial checker's own tracer: exact rays in three dimensions through a lens given as the frozen Lens
// package's `lens` output gives it (one record per surface from the object side: radius, 0 flat, positive with its
// center on the film side; thickness to the next surface; the index after it; the clear semi-diameter; stop), onto a
// film plane, and the statistics of a film image. z runs along the axis from the first vertex toward the film, x is
// right and y up, in millimeters. It shares no code with any leg's or the reference camera's trace: a surface is met
// in its curvature form (one formula for flat and curved), and the rays are aimed at a square grid over the front
// opening.

/** @typedef {{ radius: number, thickness: number, index: number, abbe?: number, semi: number, stop: boolean }} Surface */
/** @typedef {{ width: number, height: number, cols: number, rows: number }} FilmGrid */
/** @typedef {{ kind: "light", x: number, y: number, distance: number } | { kind: "disc", x: number, y: number, distance: number, radius: number }} Shape  where a source is, and how wide */
/** @typedef {Shape & { wavelength: number }} Source  a shape and the wavelength of its light, in nanometers */
/** @typedef {{ x: number, y: number, z: number, share: number }} SourcePoint */

/** The three lines the task's formula is fitted through, in nanometers: d (where a wire's `index` is measured), F and C. */
export const LINES = Object.freeze({ d: 587.6, F: 486.1, C: 656.3 });

/**
 * The index at a wavelength, by the task's one formula (docs/task.md, "Wavelengths"): a two-term Cauchy fit
 * n(λ) = A + B/λ², with B = (nd − 1) / (vd × (1/λF² − 1/λC²)) and A = nd − B/λd². An Abbe number of 0 is the wire's
 * way to say "no dispersion" (air): the index is nd at every wavelength.
 * @param {number} nd the index at the d line @param {number} vd the Abbe number, 0 for none @param {number} nm the wavelength in nanometers
 */
export function indexAt(nd, vd, nm) {
  if (vd === 0) return nd;
  const B = (nd - 1) / (vd * (1 / LINES.F ** 2 - 1 / LINES.C ** 2));
  return nd - B / LINES.d ** 2 + B / nm ** 2;
}

/**
 * A lens as light of one wavelength meets it: each surface's index moved to that wavelength, the rest as it was.
 * @template {Surface} S @param {readonly S[]} lens @param {number} nm @returns {S[]}
 */
export function atWavelength(lens, nm) {
  return lens.map((s) => ({ ...s, index: indexAt(s.index, s.abbe ?? 0, nm) }));
}

/**
 * One ray through every surface: where it left the last one and its direction there, or null when it is blocked (it
 * misses a surface, lands on or outside a clear semi-diameter, or is totally reflected).
 * @param {readonly Surface[]} lens @param {readonly number[]} p @param {readonly number[]} d a unit direction, d[2] > 0
 * @returns {{ p: number[], d: number[] } | null}
 */
export function traceRay(lens, p, d) {
  let [x, y, z] = p;
  let [dx, dy, dz] = d;
  let vertex = 0, n = 1;
  for (const s of lens) {
    const c = s.radius === 0 ? 0 : 1 / s.radius;
    // the surface about its vertex: c(x² + y² + z²) − 2z = 0
    const oz = z - vertex;
    const B = c * (x * dx + y * dy + oz * dz) - dz;
    const C = c * (x * x + y * y + oz * oz) - 2 * oz;
    const disc = B * B - c * C;
    if (disc < 0) return null;
    const t = C / (-B + Math.sqrt(disc));
    x += t * dx; y += t * dy; z += t * dz;
    if (Math.hypot(x, y) >= s.semi) return null;
    // the unit normal facing the arriving ray
    const nx = c * x, ny = c * y, nz = c * (z - vertex) - 1;
    const eta = n / s.index;
    const cosIn = -(nx * dx + ny * dy + nz * dz);
    const k = 1 - eta * eta * (1 - cosIn * cosIn);
    if (k < 0) return null;
    const g = eta * cosIn - Math.sqrt(k);
    dx = eta * dx + g * nx; dy = eta * dy + g * ny; dz = eta * dz + g * nz;
    n = s.index;
    vertex += s.thickness;
  }
  return { p: [x, y, z], d: [dx, dy, dz] };
}

/** How many points across a disc source's diameter. */
const DISC_GRID = 11;

/**
 * A source as points, each with its share of the source's light: a light is one point, a disc a square grid of points
 * inside it, each shining equally in every direction.
 * @param {Shape} source @returns {SourcePoint[]}
 */
export function sourcePoints(source) {
  if (source.kind === "light") return [{ x: source.x, y: source.y, z: -source.distance, share: 1 }];
  /** @type {SourcePoint[]} */
  const out = [];
  for (let i = 0; i < DISC_GRID; i++) {
    for (let j = 0; j < DISC_GRID; j++) {
      const u = (2 * (i + 0.5)) / DISC_GRID - 1, v = (2 * (j + 0.5)) / DISC_GRID - 1;
      if (u * u + v * v <= 1) out.push({ x: source.x + u * source.radius, y: source.y + v * source.radius, z: -source.distance, share: 0 });
    }
  }
  for (const p of out) p.share = 1 / out.length;
  return out;
}

/**
 * The film image of source points through a lens: each point's rays, aimed at a `grid` by `grid` square grid over
 * the front opening (a little wider, since a curved front surface is met off its vertex plane), each adding the solid
 * angle it stands for to the cell it lands in. The film is `behind` the last vertex, centered on the axis; value
 * `row × cols + col`, the column counted from the left (−x) and the row from the bottom (−y).
 * @param {readonly Surface[]} lens @param {FilmGrid & { behind: number }} film @param {readonly SourcePoint[]} points @param {{ grid?: number }} [options]
 * @returns {number[]}
 */
export function expose(lens, film, points, options = {}) {
  const out = new Array(film.cols * film.rows).fill(0);
  if (!lens.length) return out;
  const grid = options.grid ?? 81;
  const reach = lens[0].semi * 1.15;
  let plane = 0;
  for (let i = 0; i < lens.length - 1; i++) plane += lens[i].thickness;
  plane += film.behind;
  for (const s of points) {
    for (let i = 0; i < grid; i++) {
      for (let j = 0; j < grid; j++) {
        const ax = ((2 * (i + 0.5)) / grid - 1) * reach, ay = ((2 * (j + 0.5)) / grid - 1) * reach;
        const vx = ax - s.x, vy = ay - s.y, vz = -s.z;
        const len = Math.hypot(vx, vy, vz);
        const ray = traceRay(lens, [s.x, s.y, s.z], [vx / len, vy / len, vz / len]);
        if (!ray || ray.d[2] <= 0) continue;
        const t = (plane - ray.p[2]) / ray.d[2];
        const col = Math.floor(((ray.p[0] + t * ray.d[0]) / film.width + 0.5) * film.cols);
        const row = Math.floor(((ray.p[1] + t * ray.d[1]) / film.height + 0.5) * film.rows);
        if (col < 0 || col >= film.cols || row < 0 || row >= film.rows) continue;
        out[row * film.cols + col] += (s.share * (vz / len)) / (len * len);
      }
    }
  }
  return out;
}

/**
 * A film image's statistics: its total, where its light's center is (mm from the axis, each cell at its center), and
 * its RMS radius about that center (mm). An empty film is all zeros.
 * @param {readonly number[]} values @param {FilmGrid} film
 * @returns {{ total: number, x: number, y: number, rms: number }}
 */
export function filmStats(values, film) {
  const cw = film.width / film.cols, ch = film.height / film.rows;
  const at = (/** @type {number} */ i) => [((i % film.cols) + 0.5) * cw - film.width / 2, (Math.floor(i / film.cols) + 0.5) * ch - film.height / 2];
  let total = 0, sx = 0, sy = 0;
  values.forEach((v, i) => { const [x, y] = at(i); total += v; sx += v * x; sy += v * y; });
  if (!(total > 0)) return { total: 0, x: 0, y: 0, rms: 0 };
  const x = sx / total, y = sy / total;
  let spread = 0;
  values.forEach((v, i) => { const [px, py] = at(i); spread += v * ((px - x) ** 2 + (py - y) ** 2); });
  return { total, x, y, rms: Math.sqrt(spread / total) };
}
