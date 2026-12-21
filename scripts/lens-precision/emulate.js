// lens.bench's trace (the textbook quadratic about the center) with a choice, for each group of expressions at each
// surface, of f32 or f64. Every operation of a group in f32 rounds its operands and its result with Math.fround, which
// for + - * / and sqrt is exactly f32 arithmetic. attribute.js holds it, all in f32, to the interpreter bit for bit.

/** The groups an error can enter by. `input` is the ray and the surface's numbers. */
export const GROUPS = /** @type {const} */ (["input", "disc", "root", "point", "normal", "refract", "transfer"]);

/** @typedef {typeof GROUPS[number]} Group */
/** @typedef {{ x: number, y: number, code: number, at: number, cosines: number[] }} Traced `cosines`: of the angle of incidence at each surface reached */

/** @param {boolean} single */
function arithmetic(single) {
  const r = single ? Math.fround : (/** @type {number} */ v) => v;
  return {
    r,
    add: (/** @type {number} */ a, /** @type {number} */ b) => r(r(a) + r(b)),
    sub: (/** @type {number} */ a, /** @type {number} */ b) => r(r(a) - r(b)),
    mul: (/** @type {number} */ a, /** @type {number} */ b) => r(r(a) * r(b)),
    div: (/** @type {number} */ a, /** @type {number} */ b) => r(r(a) / r(b)),
    sqrt: (/** @type {number} */ a) => r(Math.sqrt(r(a))),
    dot: (/** @type {number[]} */ a, /** @type {number[]} */ b) => r(r(r(r(a[0]) * r(b[0])) + r(r(a[1]) * r(b[1]))) + r(r(a[2]) * r(b[2]))),
  };
}

/**
 * @param {{ r: number, z: number, semi: number, n: number }[]} lens
 * @param {number[]} origin @param {number[]} heading @param {number} zImage
 * @param {(group: Group, surface: number) => boolean} single whether a group at a surface is computed in f32 (`transfer` is surface `lens.length`)
 * @returns {Traced}
 */
export function trace(lens, origin, heading, zImage, single) {
  const input = arithmetic(single("input", 0));
  let p = origin.map(input.r);
  let d = heading.map(input.r);
  let nIn = 1;
  /** @type {number[]} */
  const cosines = [];
  for (let i = 0; i < lens.length; i++) {
    const given = arithmetic(single("input", i));
    const radius = given.r(lens[i].r);
    const z = given.r(lens[i].z);
    const semi = given.r(lens[i].semi);
    const n = given.r(lens[i].n);
    const D = arithmetic(single("disc", i));
    const R = arithmetic(single("root", i));
    const P = arithmetic(single("point", i));
    const N = arithmetic(single("normal", i));
    const F = arithmetic(single("refract", i));
    let t;
    if (radius === 0) {
      t = R.div(R.sub(z, p[2]), d[2]);
    } else {
      const oc = [p[0], p[1], D.sub(p[2], D.add(z, radius))];
      const b = D.dot(oc, d);
      const c = D.sub(D.dot(oc, oc), D.mul(radius, radius));
      const disc = D.sub(D.mul(b, b), c);
      if (disc < 0) return { x: 0, y: 0, code: 1, at: i, cosines };
      const q = R.sqrt(disc);
      t = radius > 0 ? R.sub(-b, q) : R.add(-b, q);
    }
    p = [P.add(p[0], P.mul(d[0], t)), P.add(p[1], P.mul(d[1], t)), P.add(p[2], P.mul(d[2], t))];
    if (P.sqrt(P.add(P.mul(p[0], p[0]), P.mul(p[1], p[1]))) > semi) return { x: 0, y: 0, code: 2, at: i, cosines };
    let m = [0, 0, 1];
    if (radius !== 0) m = [N.div(p[0], radius), N.div(p[1], radius), N.div(N.sub(p[2], N.add(z, radius)), radius)];
    if (N.dot(m, d) > 0) m = [-m[0], -m[1], -m[2]];
    const cosi = -F.dot(m, d);
    cosines.push(cosi);
    const mu = F.div(nIn, n);
    const k = F.sub(1, F.mul(F.mul(mu, mu), F.sub(1, F.mul(cosi, cosi))));
    if (k < 0) return { x: 0, y: 0, code: 3, at: i, cosines };
    const f = F.sub(F.mul(mu, cosi), F.sqrt(k));
    d = [F.add(F.mul(d[0], mu), F.mul(m[0], f)), F.add(F.mul(d[1], mu), F.mul(m[1], f)), F.add(F.mul(d[2], mu), F.mul(m[2], f))];
    nIn = n;
  }
  const T = arithmetic(single("transfer", lens.length));
  const t = T.div(T.sub(zImage, p[2]), d[2]);
  return { x: T.add(p[0], T.mul(t, d[0])), y: T.add(p[1], T.mul(t, d[1])), code: 0, at: 0, cosines };
}
