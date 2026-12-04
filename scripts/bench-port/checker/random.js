// A seeded generator for the checker's inputs: the same inputs on every run and machine (mulberry32).

/** @param {number} seed */
export function random(seed) {
  let a = seed >>> 0;
  const next = () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const between = (/** @type {number} */ lo, /** @type {number} */ hi) => lo + next() * (hi - lo);
  const int = (/** @type {number} */ lo, /** @type {number} */ hi) => lo + Math.floor(next() * (hi - lo + 1));
  const chance = (/** @type {number} */ p) => next() < p;
  /** @template T @param {T[]} xs @returns {T} */
  const pick = (xs) => xs[Math.floor(next() * xs.length)];
  return { next, between, int, chance, pick };
}

/** @typedef {ReturnType<typeof random>} Random */
