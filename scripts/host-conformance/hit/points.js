// The points a fixture is asked at: a grid whose step and offset are not round numbers (a round grid sits on the edges that
// round shapes have), the point the core says hits each control, and a ring of points around each of those (so a small control
// is asked about from outside it too, where the core's 12 px aim reaches).

import { keyOf } from "./headless.js";
import { BOX } from "./scene.js";

/** @typedef {import("./headless.js").Point} Point */

/** The grid's step and first point, in CSS pixels. */
export const STEP = 19;
export const FIRST = 7;
/** How far a ring point is from the control's own, and how many there are: 8 compass points at 9 px, and 8 at 5 px. */
const RINGS = [9, 5];
/** How far the core's answer must hold around a point (in each of the four axis directions) for the point to count. */
export const MARGIN = 1;

/** @param {Point} p @param {number} d @returns {Point[]} the four points `d` away along an axis */
export const axes = (p, d) => [
  { x: p.x + d, y: p.y },
  { x: p.x - d, y: p.y },
  { x: p.x, y: p.y + d },
  { x: p.x, y: p.y - d },
];

/** @returns {Point[]} the grid over the box */
export function grid() {
  /** @type {Point[]} */
  const out = [];
  for (let y = FIRST; y < BOX.height; y += STEP) for (let x = FIRST; x < BOX.width; x += STEP) out.push({ x, y });
  return out;
}

/**
 * The sample points of a fixture: the grid, and each control's landed point with its rings, kept inside the box.
 * @param {readonly Point[]} landed the points `names` says hit a control
 * @returns {Point[]} no point twice, row by row
 */
export function samplePoints(landed) {
  const all = [...grid()];
  for (const c of landed) {
    const at = { x: Math.round(c.x), y: Math.round(c.y) };
    all.push(at);
    for (const d of RINGS) {
      for (const [dx, dy] of [[d, 0], [-d, 0], [0, d], [0, -d], [d, d], [-d, d], [d, -d], [-d, -d]]) all.push({ x: at.x + dx, y: at.y + dy });
    }
  }
  const seen = new Set();
  return all
    .filter((p) => p.x >= 0 && p.y >= 0 && p.x < BOX.width && p.y < BOX.height)
    .filter((p) => !seen.has(keyOf(p)) && seen.add(keyOf(p)))
    .sort((a, b) => a.y - b.y || a.x - b.x);
}

/**
 * Every point the core is asked at: the samples and the points `MARGIN` px away from each along an axis.
 * @param {readonly Point[]} samples
 * @returns {Point[]} no point twice
 */
export function coreQueries(samples) {
  const seen = new Set();
  return samples
    .flatMap((p) => [p, ...axes(p, MARGIN)])
    .filter((p) => !seen.has(keyOf(p)) && seen.add(keyOf(p)));
}
