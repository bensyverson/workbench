// The camera's optics: the glass index at a wavelength, the rays of each source through the lens the wire
// delivers, and the film they land on. Plain JavaScript; no imports. Lengths in millimetres, wavelengths in nm.

const LAMBDA_D = 587.6, LAMBDA_F = 486.1, LAMBDA_C = 656.3;
const DISPERSION = 1 / (LAMBDA_F * LAMBDA_F) - 1 / (LAMBDA_C * LAMBDA_C);

// Rays per source point: PUPIL_RINGS equal-area rings, each cut into PUPIL_SEGMENTS.
const PUPIL_RINGS = 16, PUPIL_SEGMENTS = 32;
// A disc is sampled on rings with 4 * (2k + 1) points each: equal-area cells.
const DISC_RINGS = 8;
// Light per ray at one millimetre (the 1/D^2 falloff times cos, as a fraction of a unit point source).
// The film's numbers are on this scale; the checker and the view only use their ratios.
const LIGHT_UNIT = 1e6;

// n(λ) = A + B / λ², from the index nd and Abbe number vd at the d line. An Abbe number of 0: the index at every λ.
export function indexAt(nd, vd, lambda) {
  if (vd === 0) return nd;
  const B = (nd - 1) / (vd * DISPERSION);
  const A = nd - B / (LAMBDA_D * LAMBDA_D);
  return A + B / (lambda * lambda);
}

// A wavelength as an sRGB colour in 0 to 1, for the photograph. Piecewise-linear spectral approximation with
// the brightness falling off toward the ends of the visible range.
export function wavelengthRGB(lambda) {
  let r, g, b;
  if (lambda < 440) { r = (440 - lambda) / 60; g = 0; b = 1; }
  else if (lambda < 490) { r = 0; g = (lambda - 440) / 50; b = 1; }
  else if (lambda < 510) { r = 0; g = 1; b = (510 - lambda) / 20; }
  else if (lambda < 580) { r = (lambda - 510) / 70; g = 1; b = 0; }
  else if (lambda < 645) { r = 1; g = (645 - lambda) / 65; b = 0; }
  else { r = 1; g = 0; b = 0; }
  let k = 1;
  if (lambda < 420) k = 0.3 + 0.7 * (lambda - 380) / 40;
  else if (lambda > 700) k = 0.3 + 0.7 * (780 - lambda) / 80;
  k = Math.max(0, Math.min(1, k));
  return [r * k, g * k, b * k];
}

// The lens at one wavelength: each surface with its vertex on the axis (z measured from the first surface) and
// the index of the glass that follows it.
function surfacesAt(lens, lambda) {
  const surfaces = [];
  let z = 0;
  for (const s of lens) {
    surfaces.push({ R: s.radius, z, semi: s.semi, n: indexAt(s.index, s.abbe, lambda) });
    z += s.thickness;
  }
  return surfaces;
}

// One ray from p along the unit direction d, through every surface in turn, to the film at zFilm. Null when a
// surface's opening stops it, when it is totally reflected, or when it never reaches the film.
function throughLens(px, py, pz, dx, dy, dz, surfaces, zFilm) {
  let nPrev = 1;
  for (const s of surfaces) {
    let t, nx, ny, nz;
    if (s.R === 0) {
      if (dz === 0) return null;
      t = (s.z - pz) / dz;
      if (!(t > 1e-12)) return null;
      nx = 0; ny = 0; nz = -1;
    } else {
      // The sphere's centre sits on the axis at z = vertex + R. Take the crossing on the cap that holds the vertex.
      const cz = s.z + s.R;
      const ox = px, oy = py, oz = pz - cz;
      const b = ox * dx + oy * dy + oz * dz;
      const c = ox * ox + oy * oy + oz * oz - s.R * s.R;
      const disc = b * b - c;
      if (disc < 0) return null;
      const root = Math.sqrt(disc);
      let best = Infinity;
      for (const tt of [-b - root, -b + root]) {
        if (!(tt > 1e-12) || tt >= best) continue;
        const qz = oz + tt * dz;
        if (qz / s.R < 0) best = tt;
      }
      if (best === Infinity) return null;
      t = best;
      nx = (px + t * dx) / s.R; ny = (py + t * dy) / s.R; nz = (oz + t * dz) / s.R;
    }
    px += t * dx; py += t * dy; pz += t * dz;
    if (px * px + py * py > s.semi * s.semi) return null;
    // Refraction (vector form of Snell's law). The normal points back toward the incoming ray.
    const cosI = -(dx * nx + dy * ny + dz * nz);
    const eta = nPrev / s.n;
    const k = 1 - eta * eta * (1 - cosI * cosI);
    if (k < 0) return null;
    const f = eta * cosI - Math.sqrt(k);
    dx = eta * dx + f * nx; dy = eta * dy + f * ny; dz = eta * dz + f * nz;
    const len = Math.hypot(dx, dy, dz);
    dx /= len; dy /= len; dz /= len;
    nPrev = s.n;
  }
  if (dz <= 0) return null;
  const tf = (zFilm - pz) / dz;
  return [px + tf * dx, py + tf * dy];
}

// Points across the first surface's opening, equal area each: where the rays of one source point are aimed.
function pupilPoints(radius) {
  const out = [];
  for (let k = 0; k < PUPIL_RINGS; k++) {
    const r = radius * Math.sqrt((k + 0.5) / PUPIL_RINGS);
    const offset = (k % 2) * 0.5;
    for (let j = 0; j < PUPIL_SEGMENTS; j++) {
      const a = 2 * Math.PI * (j + offset) / PUPIL_SEGMENTS;
      out.push([r * Math.cos(a), r * Math.sin(a)]);
    }
  }
  return out;
}

// The points a source is made of, each with the share of its light it carries. A light is one point; a disc is
// sampled evenly over its area and shares one unit of light among its points.
function sourcePoints(src) {
  if (src.kind === "light") return [{ x: src.x, y: src.y, z: -src.distance, w: 1 }];
  const pts = [{ x: src.x, y: src.y, z: -src.distance }];
  for (let k = 0; k < DISC_RINGS; k++) {
    const r = src.radius * Math.sqrt((k + 0.5) / DISC_RINGS);
    const m = 4 * (2 * k + 1);
    for (let j = 0; j < m; j++) {
      const a = 2 * Math.PI * (j + 0.5 * (k % 2)) / m;
      pts.push({ x: src.x + r * Math.cos(a), y: src.y + r * Math.sin(a), z: -src.distance });
    }
  }
  const share = 1 / pts.length;
  for (const p of pts) p.w = share;
  return pts;
}

// Expose the film to every source. lens: the surfaces the wire delivers. film: { width, height, cols, rows, behind }.
// sources: { kind: "light" | "disc", x, y, distance, radius?, wavelength }. Returns the cells' light and colour.
export function expose(lens, film, sources) {
  const cols = film.cols, rows = film.rows, cells = cols * rows;
  const light = new Array(cells).fill(0);
  const red = new Array(cells).fill(0), green = new Array(cells).fill(0), blue = new Array(cells).fill(0);
  let landed = 0;
  if (lens.length >= 2) {
    const pupil = pupilPoints(lens[0].semi);
    const cw = film.width / cols, ch = film.height / rows;
    for (const src of sources) {
      const surfaces = surfacesAt(lens, src.wavelength);
      const zFilm = surfaces[surfaces.length - 1].z + film.behind;
      const [cr, cg, cb] = wavelengthRGB(src.wavelength);
      for (const p of sourcePoints(src)) {
        const dist = -p.z;
        for (const [qx, qy] of pupil) {
          const ex = qx - p.x, ey = qy - p.y, ez = -p.z;
          const D = Math.hypot(ex, ey, ez);
          const hit = throughLens(p.x, p.y, p.z, ex / D, ey / D, ez / D, surfaces, zFilm);
          if (!hit) continue;
          const col = Math.floor((hit[0] + film.width / 2) / cw);
          const row = Math.floor((hit[1] + film.height / 2) / ch);
          if (col < 0 || col >= cols || row < 0 || row >= rows) continue;
          // Equal-area pupil points, each carrying dist / D^3 (cos over D squared) of the point's share.
          const w = p.w * LIGHT_UNIT * dist / (D * D * D);
          const i = row * cols + col;
          light[i] += w; red[i] += w * cr; green[i] += w * cg; blue[i] += w * cb;
          landed += 1;
        }
      }
    }
  }
  // The photograph: each channel over the brightest channel in the film, so the brightest cell's colour is full.
  let peak = 0;
  for (let i = 0; i < cells; i++) peak = Math.max(peak, red[i], green[i], blue[i]);
  if (peak > 0) for (let i = 0; i < cells; i++) { red[i] /= peak; green[i] /= peak; blue[i] /= peak; }
  let total = 0;
  for (let i = 0; i < cells; i++) total += light[i];
  return { light, red, green, blue, total, landed };
}
