// @ts-nocheck: Bench, read by the kit from this text
// The reference's parts. Never given to a leg. Default parameters are written at every call.
import { rect, ring, band, diag, one, two } from "./prims.js";

export const PI = Math.PI;

export function vs(F, x, y0, y1, ends) {
  const out = [rect(x, y0, x + F.s, y1)];
  const e = F.serif * F.s * 1.2;
  if (e > 1) {
    if (ends === "f" || ends === "fh") out.push(rect(x - e, y0, x + F.s + e, y0 + F.t));
    if (ends === "h" || ends === "fh") out.push(rect(x - e, y1 - F.t, x + F.s + e, y1));
  }
  return out;
}

export function foot(F, x) {
  const e = F.serif * F.s * 1.2;
  const out = [];
  if (e > 1) out.push(rect(x - e, 0, x + F.s + e, 0 + F.t));
  return out;
}

export const hbTop = (F, x0, x1, y) => one(rect(x0, y - F.t, x1, y));
export const hbBot = (F, x0, x1, y) => one(rect(x0, y, x1, y + F.t));
export const hbMid = (F, x0, x1, y) => one(rect(x0, y - F.t / 2, x1, y + F.t / 2));
export const oval = (F, x0, x1, y0, y1) => ring(F, (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2);
export const arcBand = (F, cx, cy, rx, ry, a0, a1) => one(band(F, cx, cy, rx, ry, a0, a1));

export function shoulder(F, x0, x1, spring) {
  return two(band(F, (x0 + x1) / 2, spring, (x1 - x0) / 2, F.x + F.o - spring, PI, 0), rect(x1 - F.s, 0, x1, spring));
}

export const dg = (F, xa, ya, xb, yb, k) => one(diag(xa, ya, xb, yb, F.wd * k));
