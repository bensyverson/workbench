// Parts a glyph is drawn from. Each takes the face F (from face.js) and returns a list of contours.
import { quad, ring, band } from "./prims.js";

export const PI = Math.PI;

// A recipe result: its contours and the side-bearing scales.
export function G(c, l, r) { return { c: c, l: l, r: r }; }

// A rectangle, counter-clockwise (poly's order).
export function rect(x0, y0, x1, y1) {
  return quad(x0, y0, x1, y0, x1, y1, x0, y1);
}

// A stroke between two centre points, with flat horizontal ends of width wd.
export function diag(xa, ya, xb, yb, wd) {
  return quad(xa - wd / 2, ya, xa + wd / 2, ya, xb + wd / 2, yb, xb - wd / 2, yb);
}

// A vertical stem, left edge at x. fe / he: a foot slab / a head slab, when the face has serifs.
export function vs(F, x, y0, y1, fe, he) {
  const out = [];
  out.push(rect(x, y0, x + F.s, y1));
  const e = F.serif * F.s * 1.2;
  if (e > 1) {
    if (fe) out.push(rect(x - e, y0, x + F.s + e, y0 + F.t));
    if (he) out.push(rect(x - e, y1 - F.t, x + F.s + e, y1));
  }
  return out;
}

// A foot slab under a stem whose left edge is at x (nothing in a face without serifs).
export function foot(F, x, y) {
  const out = [];
  const e = F.serif * F.s * 1.2;
  if (e > 1) out.push(rect(x - e, y, x + F.s + e, y + F.t));
  return out;
}

// A horizontal bar whose top edge is at y, or standing on y, or centered on y.
export function hbTop(F, x0, x1, y) { return [rect(x0, y - F.t, x1, y)]; }
export function hbBot(F, x0, x1, y) { return [rect(x0, y, x1, y + F.t)]; }
export function hbMid(F, x0, x1, y) { return [rect(x0, y - F.t / 2, x1, y + F.t / 2)]; }

// A ring filling the box x0..x1, y0..y1.
export function oval(F, x0, x1, y0, y1) {
  return ring(F, (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2);
}

// One stroke along an ellipse, as a list.
export function arcBand(F, cx, cy, rx, ry, a0, a1) {
  return [band(F, cx, cy, rx, ry, a0, a1)];
}

// A shoulder from a stem at x0 over to a leg at x1, down to the baseline; it springs from F.x * 0.55.
export function shoulder(F, x0, x1) {
  const spring = F.x * 0.55;
  const out = [];
  out.push(band(F, (x0 + x1) / 2, spring, (x1 - x0) / 2, F.x + F.o - spring, PI, 0));
  out.push(rect(x1 - F.s, 0, x1, spring));
  return out;
}

// A diagonal stroke between two centre points; k widens a shallow one so it keeps the weight of a steep one.
export function dg(F, xa, ya, xb, yb, k) {
  return [diag(xa, ya, xb, yb, F.wd * k)];
}
