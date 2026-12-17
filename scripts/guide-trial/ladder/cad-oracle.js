// The CAD checker's oracle, in f64 and millimeters: the eight parts of tasks/cad.files/parts.md as exact solids
// (membership, nearest-surface distance, ray crossings), their volumes from closed forms or numeric integration, and
// their masses. The probe's points and rays come from `probe-spec.js`; nothing here knows the leg's method.

/** Densities in g/cm3: the four materials of parts.md. */
export const DENSITY = { steel: 7.85, aluminum: 2.7, "N-BK7": 2.51, F2: 3.61 };

/**
 * A surface sag: the distance along the axis from the vertex plane to a sphere of signed radius r (0 = flat) at radius h.
 * @param {number} r @param {number} h
 */
export const sag = (r, h) => (r === 0 ? 0 : r - Math.sign(r) * Math.sqrt(r * r - h * h));

/** @typedef {{ kind: "sphere", c: number[], r: number } | { kind: "cylinder", c: number[], axis: number, r: number } | { kind: "plane", axis: number, at: number }} Prim */
/** @typedef {{ name: string, key: string, prims: Prim[], inside: (p: number[]) => boolean, bbox: number[][], parts: { material: keyof typeof DENSITY, volume: number, inside: (p: number[]) => boolean }[] }} Part */

const sph = (/** @type {number[]} */ p, /** @type {number[]} */ c) => Math.hypot(p[0] - c[0], p[1] - c[1], p[2] - c[2]);
const cyl = (/** @type {number[]} */ p, /** @type {number[]} */ c, /** @type {number} */ axis) => Math.hypot(...[0, 1, 2].filter((i) => i !== axis).map((i) => p[i] - c[i]));

/** A lens element along z between two spheres: vertex z0 with radius r0, vertex z1 with radius r1, clear semi-diameter a. @param {number} z0 @param {number} r0 @param {number} z1 @param {number} r1 @param {number} a */
function element(z0, r0, z1, r1, a) {
  /** @type {Prim[]} */
  const prims = [{ kind: "cylinder", c: [0, 0, 0], axis: 2, r: a }];
  if (r0 !== 0) prims.push({ kind: "sphere", c: [0, 0, z0 + r0], r: Math.abs(r0) });
  else prims.push({ kind: "plane", axis: 2, at: z0 });
  if (r1 !== 0) prims.push({ kind: "sphere", c: [0, 0, z1 + r1], r: Math.abs(r1) });
  else prims.push({ kind: "plane", axis: 2, at: z1 });
  const inside = (/** @type {number[]} */ p) => {
    const h = Math.hypot(p[0], p[1]);
    return h <= a && p[2] >= z0 + sag(r0, h) && p[2] <= z1 + sag(r1, h);
  };
  // V = integral of (back - front) 2 pi h dh over the clear aperture, composite Simpson (the integrand is smooth, so 20000 panels is exact to ~1e-12).
  const N = 20000;
  const f = (/** @type {number} */ h) => (z1 + sag(r1, h) - (z0 + sag(r0, h))) * 2 * Math.PI * h;
  let s = f(0) + f(a);
  for (let i = 1; i < N; i++) s += f((a * i) / N) * (i % 2 ? 4 : 2);
  // The element's extent along z: the surfaces bend away from their vertex planes, so a meniscus reaches past its center thickness.
  let zlo = Infinity;
  let zhi = -Infinity;
  for (let i = 0; i <= 1000; i++) {
    const h = (a * i) / 1000;
    zlo = Math.min(zlo, z0 + sag(r0, h));
    zhi = Math.max(zhi, z1 + sag(r1, h));
  }
  return { prims, inside, volume: (s * (a / N)) / 3, zlo, zhi };
}

const ballAt = (/** @type {number} */ x, /** @type {number} */ r) => ({ kind: /** @type {const} */ ("sphere"), c: [x, 0, 0], r });
const infCyl = (/** @type {number} */ axis, /** @type {number} */ r) => ({ kind: /** @type {const} */ ("cylinder"), c: [0, 0, 0], axis, r });
const cubeFaces = (/** @type {number} */ h) => [0, 1, 2].flatMap((axis) => [-h, h].map((at) => ({ kind: /** @type {const} */ ("plane"), axis, at })));
const inCube = (/** @type {number[]} */ p, /** @type {number} */ h) => p.every((x) => Math.abs(x) <= h);

/** @param {number[]} lo @param {number[]} hi */
const pad = (lo, hi) => {
  const c = lo.map((x, i) => (x + hi[i]) / 2);
  const half = lo.map((x, i) => ((hi[i] - x) / 2) * 1.1);
  return { min: c.map((x, i) => x - half[i]), max: c.map((x, i) => x + half[i]) };
};

/** @returns {Part[]} */
export function parts() {
  const ball = { name: "ball", key: "ball", prims: [ballAt(0, 10)], inside: (/** @type {number[]} */ p) => sph(p, [0, 0, 0]) <= 10, vol: (4 / 3) * Math.PI * 1000, mat: /** @type {const} */ ("steel"), box: [[-10, -10, -10], [10, 10, 10]] };
  const block = { name: "drilled block", key: "drilled-block", prims: [...cubeFaces(10), infCyl(2, 4)], inside: (/** @type {number[]} */ p) => inCube(p, 10) && cyl(p, [0, 0, 0], 2) >= 4, vol: 8000 - Math.PI * 16 * 20, mat: /** @type {const} */ ("aluminum"), box: [[-10, -10, -10], [10, 10, 10]] };
  const two = { name: "two balls", key: "two-balls", prims: [ballAt(-5, 10), ballAt(5, 10)], inside: (/** @type {number[]} */ p) => sph(p, [-5, 0, 0]) <= 10 || sph(p, [5, 0, 0]) <= 10, vol: 2 * ((4 / 3) * Math.PI * 1000) - (Math.PI * (40 + 10) * 100) / 12, mat: /** @type {const} */ ("steel"), box: [[-15, -10, -10], [15, 10, 10]] };
  const over = { name: "overlap", key: "overlap", prims: [ballAt(-5, 10), ballAt(5, 10)], inside: (/** @type {number[]} */ p) => sph(p, [-5, 0, 0]) <= 10 && sph(p, [5, 0, 0]) <= 10, vol: (Math.PI * (40 + 10) * 100) / 12, mat: /** @type {const} */ ("steel"), box: [[-5, -8.66, -8.66], [5, 8.66, 8.66]] };
  const tri = { name: "tri-rod", key: "tri-rod", prims: [infCyl(0, 5), infCyl(1, 5), infCyl(2, 5)], inside: (/** @type {number[]} */ p) => [0, 1, 2].every((a) => cyl(p, [0, 0, 0], a) <= 5), vol: 8 * (2 - Math.SQRT2) * 125, mat: /** @type {const} */ ("steel"), box: [[-5, -5, -5], [5, 5, 5]] };
  /** @type {Part[]} */
  const out = [];
  for (const q of [ball, block, two, over, tri]) {
    const b = pad(q.box[0], q.box[1]);
    out.push({ name: q.name, key: q.key, prims: q.prims, inside: q.inside, bbox: [b.min, b.max], parts: [{ material: q.mat, volume: q.vol, inside: q.inside }] });
  }
  /** @param {string} name @param {string} key @param {number} a @param {{ material: "N-BK7" | "F2", e: ReturnType<typeof element> }[]} els */
  const lens = (name, key, a, els) => {
    const ins = (/** @type {number[]} */ p) => els.some((e) => e.e.inside(p));
    const b = pad([-a, -a, Math.min(...els.map((e) => e.e.zlo))], [a, a, Math.max(...els.map((e) => e.e.zhi))]);
    return { name, key, prims: els.flatMap((e) => e.e.prims), inside: ins, bbox: [b.min, b.max], parts: els.map((e) => ({ material: e.material, volume: e.e.volume, inside: e.e.inside })) };
  };
  out.push(lens("biconvex lens", "biconvex-lens", 12.5, [{ material: "N-BK7", e: element(0, 50, 6, -50, 12.5) }]));
  out.push(lens("meniscus lens", "meniscus-lens", 10, [{ material: "N-BK7", e: element(0, 30, 4, 60, 10) }]));
  out.push(lens("cemented doublet", "cemented-doublet", 12.5, [{ material: "N-BK7", e: element(0, 44.78, 6, -44.78, 12.5) }, { material: "F2", e: element(6, -44.78, 9, -812, 12.5) }]));
  return out;
}

/** Volume (mm3), mass (g) per material of one part. @param {Part} part */
export function volumesAndMasses(part) {
  return part.parts.map((q) => ({ material: q.material, volume: q.volume, mass: (q.volume * DENSITY[q.material]) / 1000 }));
}

/** Distance from p to the nearest surface of the part (every primitive's own surface, exact for each). @param {Part} part @param {number[]} p */
export function surfaceDistance(part, p) {
  let best = Infinity;
  for (const q of part.prims) {
    const d = q.kind === "sphere" ? Math.abs(sph(p, q.c) - q.r) : q.kind === "cylinder" ? Math.abs(cyl(p, q.c, q.axis) - q.r) : Math.abs(p[q.axis] - q.at);
    if (d < best) best = d;
  }
  return best;
}

/** Every t > 0 at which the ray o + t d crosses a primitive's surface. @param {Prim} q @param {number[]} o @param {number[]} d */
function crossings(q, o, d) {
  if (q.kind === "plane") return d[q.axis] === 0 ? [] : [(q.at - o[q.axis]) / d[q.axis]];
  const idx = q.kind === "sphere" ? [0, 1, 2] : [0, 1, 2].filter((i) => i !== q.axis);
  const oc = idx.map((i) => o[i] - q.c[i]);
  const dd = idx.map((i) => d[i]);
  const a = dd.reduce((s, x) => s + x * x, 0);
  const b = dd.reduce((s, x, i) => s + x * oc[i], 0);
  const c = oc.reduce((s, x) => s + x * x, 0) - q.r * q.r;
  const disc = b * b - a * c;
  if (a === 0 || disc < 0) return [];
  const s = Math.sqrt(disc);
  return [(-b - s) / a, (-b + s) / a];
}

/**
 * The first place along a unit-direction ray where membership flips between outside and inside, as t > 0; null when it never does.
 * Candidates are the primitives' crossings; each is probed 1e-7 mm either side.
 * @param {Part} part @param {number[]} o @param {number[]} d
 */
export function firstHit(part, o, d) {
  const ts = part.prims.flatMap((q) => crossings(q, o, d)).filter((t) => t > 1e-9).sort((a, b) => a - b);
  const at = (/** @type {number} */ t) => [o[0] + t * d[0], o[1] + t * d[1], o[2] + t * d[2]];
  for (const t of ts) if (part.inside(at(t - 1e-7)) !== part.inside(at(t + 1e-7))) return t;
  return null;
}
