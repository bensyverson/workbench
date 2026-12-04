// Parts a glyph is drawn from (original/parts.js). Each returns a list of contours.
import { noContours, rect, ring, band, diag } from "./prims.js";

export const PI = Math.PI;

export function one(c) {
  const out = noContours();
  out.push(c);
  return out;
}

/** A vertical stem, left edge at x. hasFoot and hasHead ask for a slab when the face has serifs. */
export function vs(F, x, y0, y1, hasFoot, hasHead) {
  const out = one(rect(x, y0, x + F.s, y1));
  const e = F.serif * F.s * 1.2;
  if (e > 1) {
    if (hasFoot) out.push(rect(x - e, y0, x + F.s + e, y0 + F.t));
    if (hasHead) out.push(rect(x - e, y1 - F.t, x + F.s + e, y1));
  }
  return out;
}

/** A foot slab on the baseline under a stem whose left edge is at x. */
export function foot(F, x) {
  const e = F.serif * F.s * 1.2;
  const out = noContours();
  if (e > 1) out.push(rect(x - e, 0, x + F.s + e, F.t));
  return out;
}

export function hbTop(F, x0, x1, y) {
  return one(rect(x0, y - F.t, x1, y));
}
export function hbBot(F, x0, x1, y) {
  return one(rect(x0, y, x1, y + F.t));
}
export function hbMid(F, x0, x1, y) {
  return one(rect(x0, y - F.t / 2, x1, y + F.t / 2));
}

/** A ring filling the box x0..x1, y0..y1. */
export function oval(F, x0, x1, y0, y1) {
  return ring(F, (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2);
}

export function arcBand(F, cx, cy, rx, ry, a0, a1) {
  return one(band(F, cx, cy, rx, ry, a0, a1));
}

/** A shoulder from a stem at x0 over to a leg at x1, down to the baseline. */
export function shoulder(F, x0, x1) {
  const spring = F.x * 0.55;
  const out = arcBand(F, (x0 + x1) / 2, spring, (x1 - x0) / 2, F.x + F.o - spring, PI, 0);
  out.push(rect(x1 - F.s, 0, x1, spring));
  return out;
}

/** A diagonal stroke between two centre points; k widens a shallow one. */
export function dg(F, xa, ya, xb, yb, k) {
  return one(diag(xa, ya, xb, yb, F.wd * k));
}
