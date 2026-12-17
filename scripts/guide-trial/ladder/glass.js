// Schott Sellmeier glasses: the catalog the lens task hands the leg (tasks/lens.files/glasses.csv) and the index at a wavelength.
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

/** @typedef {{ name: string, b: number[], c: number[], density: number, code: string }} Glass */

export const here = dirname(fileURLToPath(import.meta.url));
export const CSV = join(here, "..", "tasks", "lens.files", "glasses.csv");

/** The d, F and C lines the six-digit code is built from, in nm (Schott's: 587.5618, 486.1327, 656.2725). */
export const LINES = { d: 587.5618, F: 486.1327, C: 656.2725 };

/** @param {string} [path] @returns {Map<string, Glass>} */
export function loadGlasses(path = CSV) {
  const rows = readFileSync(path, "utf8").trim().split("\n").slice(1);
  /** @type {Map<string, Glass>} */
  const out = new Map();
  for (const row of rows) {
    const f = row.split(",");
    const n = f.slice(1, 7).map(Number);
    out.set(f[0], { name: f[0], b: n.slice(0, 3), c: n.slice(3, 6), density: Number(f[7]), code: f[8] });
  }
  return out;
}

/** The index of refraction at `nm` nanometers (Sellmeier, wavelength in micrometers inside). @param {Glass | null} g @param {number} nm */
export function index(g, nm) {
  if (g === null) return 1;
  const l2 = (nm / 1000) ** 2;
  let s = 1;
  for (let i = 0; i < 3; i++) s += (g.b[i] * l2) / (l2 - g.c[i]);
  return Math.sqrt(s);
}

/** nd and Vd from the d, F and C lines, and the six-digit code they should give. @param {Glass} g */
export function catalogCode(g) {
  const nd = index(g, LINES.d);
  const vd = (nd - 1) / (index(g, LINES.F) - index(g, LINES.C));
  return { nd, vd, code: `${String(Math.round((nd - 1) * 1000)).padStart(3, "0")}${String(Math.round(vd * 10)).padStart(3, "0")}` };
}
