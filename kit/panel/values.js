// What a value a layout passes in may be.

/** @param {unknown} v @returns {v is Record<string, unknown>} a plain object, from this realm or another */
export function isRecord(v) {
  if (typeof v !== "object" || v === null || Array.isArray(v)) return false;
  const proto = Object.getPrototypeOf(v);
  return proto === null || Object.getPrototypeOf(proto) === null;
}

/** @param {unknown} v @returns {boolean} whether it is data a send can carry */
export function isData(v) {
  if (v === null || typeof v === "string" || typeof v === "boolean") return true;
  if (typeof v === "number") return Number.isFinite(v);
  if (Array.isArray(v)) return v.every(isData);
  return isRecord(v) && Object.values(v).every(isData);
}
