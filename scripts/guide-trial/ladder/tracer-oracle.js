// Rung 4's oracle numbers in f64 (design 4.8): the deviation of a prism at minimum deviation, from the Sellmeier index of
// a catalog glass. Usage: imported by check-tracer.js and derive.js.
import { LINES, index } from "./glass.js";

const DEG = 180 / Math.PI;

/** Minimum deviation of a prism of apex `apexDeg` and index `n`, in degrees: delta = 2 asin(n sin(A/2)) - A. @param {number} n @param {number} apexDeg */
export function minDeviation(n, apexDeg) {
  const half = (apexDeg / 2) / DEG;
  return 2 * Math.asin(n * Math.sin(half)) * DEG - apexDeg;
}

/** The F and C line deviations of a prism and their spread (F minus C), degrees. @param {import("./glass.js").Glass} glass @param {number} apexDeg */
export function prismDeviations(glass, apexDeg) {
  const F = minDeviation(index(glass, LINES.F), apexDeg);
  const C = minDeviation(index(glass, LINES.C), apexDeg);
  return { F, C, spread: F - C };
}
