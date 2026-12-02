// Parts a glyph is drawn from. Each takes the face F (from face.js) and returns a list of contours, so a recipe is a
// spread of parts. Nothing here holds a number of its own that a face-level setting could own.
import { rect, ring, band, diag } from "./prims.js";

export const PI = Math.PI;

/** A vertical stem, left edge at x. `ends` is "f" for a foot slab, "h" for a head slab, when the face has serifs. */
export function vs(F, x, y0, y1, ends = "") {
  const out = [rect(x, y0, x + F.s, y1)];
  const e = F.serif * F.s * 1.2;
  if (e > 1) {
    if (ends.includes("f")) out.push(rect(x - e, y0, x + F.s + e, y0 + F.t));
    if (ends.includes("h")) out.push(rect(x - e, y1 - F.t, x + F.s + e, y1));
  }
  return out;
}

/** A foot slab under a stem whose left edge is at x (nothing in a face without serifs). */
export function foot(F, x, y = 0) {
  const e = F.serif * F.s * 1.2;
  return e > 1 ? [rect(x - e, y, x + F.s + e, y + F.t)] : [];
}

/** A horizontal bar whose top edge is at y. */
export const hbTop = (F, x0, x1, y) => [rect(x0, y - F.t, x1, y)];
/** A horizontal bar standing on y. */
export const hbBot = (F, x0, x1, y) => [rect(x0, y, x1, y + F.t)];
/** A horizontal bar centered on y. */
export const hbMid = (F, x0, x1, y) => [rect(x0, y - F.t / 2, x1, y + F.t / 2)];

/** A ring filling the box x0..x1, y0..y1. */
export const oval = (F, x0, x1, y0, y1) => ring(F, (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2);

/** One stroke along an ellipse, as a list. */
export const arcBand = (F, cx, cy, rx, ry, a0, a1) => [band(F, cx, cy, rx, ry, a0, a1)];

/** A shoulder from a stem at x0 over to a leg at x1, down to the baseline; it springs from `spring`. */
export function shoulder(F, x0, x1, spring = F.x * 0.55) {
  return [band(F, (x0 + x1) / 2, spring, (x1 - x0) / 2, F.x + F.o - spring, PI, 0), rect(x1 - F.s, 0, x1, spring)];
}

/** A diagonal stroke between two centre points; k widens a shallow one so it keeps the weight of a steep one. */
export const dg = (F, xa, ya, xb, yb, k = 1) => [diag(xa, ya, xb, yb, F.wd * k)];

/** The bowl of a D, B, P or R: bars along the top and bottom, a half ring on the right. */
export function halfBowl(F, x0, x1, y0, y1) {
  const ry = (y1 - y0) / 2;
  const rx = Math.min((x1 - x0) * 0.62, ry * 1.1);
  const cx = x1 - rx;
  return [...hbBot(F, x0, cx, y0), ...hbTop(F, x0, cx, y1), band(F, cx, (y0 + y1) / 2, rx, ry, PI / 2, -PI / 2)];
}
