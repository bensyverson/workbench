// The reference camera's exposure: every source point sends rays at a sunflower of points over the lens's front
// opening; each ray is refracted surface by surface in three dimensions (z along the axis toward the film) and, when
// it clears every opening, adds its share of light to the film cell it lands in. Each source has a wavelength: its
// rays meet every glass at the index the glass has there, by the task's formula from the wire's index and Abbe number.

const RAYS = 1500;
const DISC_POINTS = 60;
const GOLDEN = Math.PI * (3 - Math.sqrt(5));

/** n points spread evenly over a disc of radius r. */
function sunflower(n, r) {
  const out = [];
  for (let i = 0; i < n; i++) {
    const rho = r * Math.sqrt((i + 0.5) / n), phi = i * GOLDEN;
    out.push([rho * Math.cos(phi), rho * Math.sin(phi)]);
  }
  return out;
}

/** The scene's source points: [x, y, z, share, wavelength in nm]. */
function sources(record) {
  const out = [];
  for (const [x, y, d, nm] of record.light ?? []) out.push([x, y, -d, 1, nm]);
  for (const [x, y, d, o] of record.disc ?? []) {
    for (const [dx, dy] of sunflower(DISC_POINTS, o.radius)) out.push([x + dx, y + dy, -d, 1 / DISC_POINTS, o.wavelength]);
  }
  return out;
}

const D = 587.6, F = 486.1, C = 656.3;

/** A glass's index at a wavelength: a two-term Cauchy fit through the d, F and C lines. An Abbe number of 0 is no dispersion. */
function indexAt(nd, vd, nm) {
  if (vd === 0) return nd;
  const B = (nd - 1) / (vd * (1 / (F * F) - 1 / (C * C)));
  const A = nd - B / (D * D);
  return A + B / (nm * nm);
}

/** A wavelength's tint for the film view, as shares of red, green and blue that add up to 1: a coarse three-hump map. */
function tint(nm) {
  const hump = (center, width) => Math.max(0, 1 - Math.abs(nm - center) / width);
  const r = hump(640, 110) + 0.35 * hump(400, 40), g = hump(540, 90), b = hump(450, 80);
  const sum = r + g + b;
  return sum > 0 ? [r / sum, g / sum, b / sum] : [1 / 3, 1 / 3, 1 / 3];
}

const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];

/** One ray through the lens: where it crosses the plane `behind` the last vertex, or null when it is blocked. */
function through(lens, p, d, behind) {
  let vertex = 0, n = 1;
  for (const s of lens) {
    let normal = [0, 0, -1];
    if (s.radius === 0) {
      const t = (vertex - p[2]) / d[2];
      p = [p[0] + t * d[0], p[1] + t * d[1], vertex];
    } else {
      const center = [0, 0, vertex + s.radius];
      const oc = [p[0], p[1], p[2] - center[2]];
      const b = dot(oc, d);
      const q = b * b - (dot(oc, oc) - s.radius * s.radius);
      if (q < 0) return null;
      const t = s.radius > 0 ? -b - Math.sqrt(q) : -b + Math.sqrt(q);
      p = [p[0] + t * d[0], p[1] + t * d[1], p[2] + t * d[2]];
      // the normal that faces the arriving ray
      normal = [(p[0] - center[0]) / s.radius, (p[1] - center[1]) / s.radius, (p[2] - center[2]) / s.radius];
      if (dot(normal, d) > 0) normal = [-normal[0], -normal[1], -normal[2]];
    }
    if (Math.hypot(p[0], p[1]) > s.semi) return null;
    const eta = n / s.index;
    const cosIn = -dot(normal, d);
    const k = 1 - eta * eta * (1 - cosIn * cosIn);
    if (k < 0) return null;
    const f = eta * cosIn - Math.sqrt(k);
    d = [eta * d[0] + f * normal[0], eta * d[1] + f * normal[1], eta * d[2] + f * normal[2]];
    n = s.index;
    vertex += s.thickness;
  }
  if (d[2] <= 0) return null;
  // the last surface's thickness is 0, so `vertex` is still its vertex
  const t = (vertex + behind - p[2]) / d[2];
  return [p[0] + t * d[0], p[1] + t * d[1]];
}

export function expose(record, lens) {
  const [width, height, { cols, rows, behind }] = record.film;
  const dark = () => new Array(cols * rows).fill(0);
  const film = dark(), red = dark(), green = dark(), blue = dark();
  let sent = 0, reached = 0;
  if (!lens.length) return { film, red, green, blue, sent, reached, surfaces: 0 };
  const targets = sunflower(RAYS, lens[0].semi * 1.1);
  for (const [x, y, z, share, nm] of sources(record)) {
    // the lens as this source's light meets it
    const lensNow = lens.map((s) => ({ ...s, index: indexAt(s.index, s.abbe, nm) }));
    const [tr, tg, tb] = tint(nm);
    for (const [tx, ty] of targets) {
      sent += 1;
      const to = [tx - x, ty - y, -z];
      const len = Math.hypot(to[0], to[1], to[2]);
      const d = [to[0] / len, to[1] / len, to[2] / len];
      const hit = through(lensNow, [x, y, z], d, behind);
      if (!hit) continue;
      const col = Math.floor((hit[0] + width / 2) / width * cols), row = Math.floor((hit[1] + height / 2) / height * rows);
      if (col < 0 || col >= cols || row < 0 || row >= rows) continue;
      reached += 1;
      // the solid angle one target stands for, seen from the source
      const light = share * d[2] / (len * len), cell = row * cols + col;
      film[cell] += light; red[cell] += light * tr; green[cell] += light * tg; blue[cell] += light * tb;
    }
  }
  return { film, red, green, blue, sent, reached, surfaces: lens.length };
}
