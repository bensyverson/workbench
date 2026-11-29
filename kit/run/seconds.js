// What a run takes as a time: seconds as a float, a rational, or rational text, as an exact rational of at least 0.
// A float is mapped monotonically, so a host's slider or clock keeps the order it means (x < y gives toQ(x) <= toQ(y)):
//   1. a float within 1e-12 (relative) of a rational with a denominator up to SMALL is that rational, exactly;
//   2. any other float goes to the nearest microsecond, held strictly between its two neighbors among the rationals
//      with a denominator up to SMALL, so a microsecond never lands on the far side of a rational rule 1 would keep.
// Within one gap between neighbors rule 2 is a clamp of a monotone rounding, and rule 1 pins each neighbor, so the
// whole map is non-decreasing (a gap with no microsecond inside, which SMALL's spacing rules out, goes to the nearer
// neighbor). The neighbors are found on the float's exact value (BigInt), not on a float quotient.

import { q, parseQ, qText } from "../define/rational.js";

/** @import { Q } from "../define/rational.js" */

/** The largest denominator a float is snapped to: 1/60, 1/120, 1/1000 and their multiples. */
export const SMALL = 1000;
/** The microsecond grid every other float is rounded to. */
const GRID = 1_000_000;
/** Past this a float has no fraction worth keeping (its ulp is a whole microsecond or more): the nearest whole second. */
const WHOLE = 2 ** 32;

/** A positive finite float as an exact fraction of BigInts. @param {number} x */
function exact(x) {
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, x);
  const bits = view.getBigUint64(0);
  const e = Number((bits >> 52n) & 0x7ffn);
  const m = bits & ((1n << 52n) - 1n);
  if (e === 0) return { n: m, d: 1n << 1074n };
  return e >= 1075 ? { n: (m | (1n << 52n)) << BigInt(e - 1075), d: 1n } : { n: m | (1n << 52n), d: 1n << BigInt(1075 - e) };
}

/** The two rationals with a denominator up to SMALL that bracket x (equal when x is one), by continued fractions. @param {number} x @returns {{ lo: Q, hi: Q }} */
function neighbors(x) {
  let { n, d } = exact(x);
  for (let a = n, b = d; ;) { if (b === 0n) { n /= a; d /= a; break; } [a, b] = [b, a % b]; }
  const max = BigInt(SMALL);
  if (d <= max) { const r = q(Number(n), Number(d)); return { lo: r, hi: r }; }
  let [p0, q0, p1, q1] = [0n, 1n, 1n, 0n];
  for (;;) {
    const a = n / d;
    const q2 = q0 + a * q1;
    if (q2 > max) break;
    [p0, q0, p1, q1] = [p1, q1, p0 + a * p1, q2];
    [n, d] = [d, n - a * d];
  }
  const k = (max - q0) / q1;
  const a = q(Number(p0 + k * p1), Number(q0 + k * q1)), b = q(Number(p1), Number(q1));
  return a.n * b.d <= b.n * a.d ? { lo: a, hi: b } : { lo: b, hi: a };
}

/** A float of at least 0 as a rational. @param {number} x @returns {Q} */
function fromFloat(x) {
  if (x === 0) return q(0);
  if (x >= WHOLE) return q(Math.round(x));
  const { lo, hi } = neighbors(x);
  const near = 1e-12 * Math.max(1, x);
  if (x - lo.n / lo.d <= near) return lo;
  if (hi.n / hi.d - x <= near) return hi;
  // the microsecond points strictly inside the gap: first above lo, last below hi
  const G = BigInt(GRID);
  const first = (BigInt(lo.n) * G) / BigInt(lo.d) + 1n;
  const last = (BigInt(hi.n) * G + BigInt(hi.d) - 1n) / BigInt(hi.d) - 1n;
  if (first > last) return x - lo.n / lo.d <= hi.n / hi.d - x ? lo : hi;
  const g = BigInt(Math.round(x * GRID));
  return q(Number(g < first ? first : g > last ? last : g), GRID);
}

/** A number, a rational or rational text, as a rational of at least 0. @param {number | Q | string} t @returns {Q} */
export function toQ(t) {
  const r = typeof t === "number" ? (Number.isFinite(t) ? (t < 0 ? q(-1) : fromFloat(t)) : null)
    : typeof t === "string" ? (/^-?\d+(\/[1-9]\d*)?$/.test(t) ? parseQ(t) : null)
    : t !== null && typeof t === "object" && Number.isInteger(/** @type {any} */ (t).n) && Number.isInteger(/** @type {any} */ (t).d) && /** @type {any} */ (t).d > 0 ? t : null;
  // anything else would never compare past an instant, and the run would step forever
  if (!r) throw new Error(`${typeof t === "string" ? JSON.stringify(t) : String(t)} is not a time a run can stamp: seconds as a finite number, a rational, or "<n>/<d>"`);
  if (r.n < 0) throw new Error(`a run time is at least 0, not ${typeof t === "number" ? String(t) : qText(r)}`);
  return r;
}
