// What a value a layout passes in may be.

/** The most a size, a gap or a side of a cell may be, in px: sums of much larger ones stop being numbers. */
export const MOST = 1e6;

/** Deeper than any send a person writes, and what stops one that holds itself. */
const DEPTH = 100;

/** @param {unknown} v @returns {v is Record<string, unknown>} a plain object, from this realm or another */
export function isRecord(v) {
  if (typeof v !== "object" || v === null || Array.isArray(v)) return false;
  const proto = Object.getPrototypeOf(v);
  return proto === null || Object.getPrototypeOf(proto) === null;
}

/** @param {unknown} v @param {number} [depth] @returns {boolean} whether it is data a send can carry */
export function isData(v, depth = 0) {
  if (v === null || typeof v === "string" || typeof v === "boolean") return true;
  if (typeof v === "number") return Number.isFinite(v);
  if (depth >= DEPTH) return false;
  const inside = (/** @type {unknown} */ x) => isData(x, depth + 1);
  if (Array.isArray(v)) return v.every(inside);
  return isRecord(v) && Object.values(v).every(inside);
}
