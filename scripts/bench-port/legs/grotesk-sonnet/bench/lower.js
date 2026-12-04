// Lowercase recipes (original/lower.js): each gives { c, l, r }.
import { noContours, rect, flatten } from "./prims.js";
import { PI, one, vs, foot, hbTop, hbMid, oval, arcBand, shoulder, dg } from "./parts.js";

export function G(c, l, r) {
  return { c, l, r };
}
export function dot(F, x) {
  return one(rect(x, F.x + F.s * 0.45, x + F.s, F.x + F.s * 1.45));
}
export function bowlAt(F, x0, x1) {
  return oval(F, x0, x1, -F.o, F.x + F.o);
}
export function bowl(F) {
  return bowlAt(F, 0, 440 * F.w);
}
export function hook(F, cx, cy, rx, ry) {
  return arcBand(F, cx, cy, rx, ry, 0, -PI * 0.85);
}

export function glyphA(F) {
  const w = 420 * F.w;
  if (!F.a2) return G([...bowlAt(F, 0, w), ...vs(F, w - F.s, 0, F.x, true, false)], 0.8, 1);
  const cy = F.x * 0.7;
  return G([
    ...arcBand(F, w / 2, cy, w / 2, F.x + F.o - cy, PI * 0.87, 0),
    ...oval(F, w * 0.04, w, -F.o, F.x * 0.54),
    ...vs(F, w - F.s, 0, cy, true, false),
  ], 0.9, 1);
}
export function glyphE(F) {
  const rx = 225 * F.w;
  return G([...arcBand(F, rx, F.x / 2, rx, F.x / 2 + F.o, 0, PI * 1.72), ...hbMid(F, 0, 2 * rx, F.x / 2)], 0.8, 0.9);
}
export function glyphF(F) {
  const rx = 150 * F.w, ry = 140, x0 = 0;
  return G([
    ...vs(F, x0, 0, F.A - ry, true, false),
    ...arcBand(F, x0 + rx, F.A - ry, rx, ry, PI, PI * 0.2),
    ...hbTop(F, -70 * F.w, x0 + F.s + 160 * F.w, F.x),
  ], 0.7, 0.5);
}
export function glyphG(F) {
  const w = 440 * F.w;
  const yh = F.D * 0.35;
  if (!F.g2) {
    return G([
      ...bowlAt(F, 0, w), ...vs(F, w - F.s, yh, F.x, false, false),
      ...arcBand(F, w / 2, yh, w / 2, yh - F.D, 0, -PI * 0.86),
    ], 0.8, 1);
  }
  return G([
    ...oval(F, 0, w * 0.95, F.x * 0.3, F.x + F.o),
    ...oval(F, w * 0.04, w * 0.9, F.D, F.x * 0.12),
    ...vs(F, w * 0.95 - F.s, F.x * 0.1, F.x * 0.5, false, false),
  ], 0.8, 0.9);
}
export function glyphH(F) {
  const w = 410 * F.w;
  return G([...vs(F, 0, 0, F.A, true, true), ...shoulder(F, 0, w), ...foot(F, w - F.s)], 1, 1);
}
export function glyphJ(F) {
  const R = Math.max(Math.min(150, -F.D * 0.6), F.s + 30);
  const cy = F.D + R, cx = 0.9 * R;
  const xs = cx + R - F.s;
  return G([...vs(F, xs, cy, F.x, false, true), ...dot(F, xs), ...hook(F, cx, cy, R, R)], 0.5, 1);
}
export function glyphK(F) {
  const w = 400 * F.w, jx = F.s + F.wd * 0.4;
  return G([
    ...vs(F, 0, 0, F.A, true, true),
    ...dg(F, w - F.wd / 2, F.x, jx, F.x * 0.36, 1),
    ...dg(F, w - F.wd / 2 + 6, 0, jx, F.x * 0.36, 1.2),
  ], 1, 0.6);
}
export function glyphM(F) {
  const w = 400 * F.w;
  return G([
    ...vs(F, 0, 0, F.x, true, true), ...shoulder(F, 0, w), ...shoulder(F, w - F.s, 2 * w - F.s),
    ...foot(F, w - F.s), ...foot(F, 2 * w - 2 * F.s),
  ], 1, 1);
}
export function glyphN(F) {
  const w = 410 * F.w;
  return G([...vs(F, 0, 0, F.x, true, true), ...shoulder(F, 0, w), ...foot(F, w - F.s)], 1, 1);
}
export function glyphR(F) {
  const w = 340 * F.w;
  return G([...vs(F, 0, 0, F.x, true, true), ...arcBand(F, w / 2, F.x * 0.55, w / 2, F.x + F.o - F.x * 0.55, PI, PI * 0.36)], 1, 0.4);
}
export function glyphS(F) {
  const rx = 210 * F.w, m = F.x / 2 - F.t / 2;
  const ryU = (F.x + F.o - m) / 2, ryL = (m + F.t + F.o) / 2;
  return G([
    ...arcBand(F, rx, m + ryU, rx, ryU, PI * 0.14, PI * 1.5),
    ...arcBand(F, rx, -F.o + ryL, rx, ryL, PI * 0.5, -PI * 0.86),
  ], 0.8, 0.8);
}
export function glyphT(F) {
  const top = F.x + (F.A - F.x) * 0.6, R = 150, rx = 150 * F.w;
  return G([
    ...vs(F, 0, R * 0.9 - F.o, top, false, true),
    ...arcBand(F, rx, R - F.o, rx, R, PI, PI * 1.78),
    ...hbTop(F, -70 * F.w, F.s + 190 * F.w, F.x),
  ], 0.6, 0.5);
}
export function glyphU(F) {
  const w = 410 * F.w, cy = F.x * 0.45;
  return G([
    ...vs(F, 0, cy, F.x, false, true), ...vs(F, w - F.s, 0, F.x, true, true),
    ...arcBand(F, w / 2, cy, w / 2, cy + F.o, PI, PI * 2),
  ], 1, 1);
}
export function glyphV(F) {
  const w = 440 * F.w;
  return G([...dg(F, F.wd / 2, F.x, w / 2, 0, 1), ...dg(F, w - F.wd / 2, F.x, w / 2, 0, 1)], 0.3, 0.3);
}
export function glyphW(F) {
  const w = 680 * F.w;
  return G([
    ...dg(F, F.wd / 2, F.x, w * 0.25, 0, 1), ...dg(F, w / 2, F.x, w * 0.25, 0, 1),
    ...dg(F, w / 2, F.x, w * 0.75, 0, 1), ...dg(F, w - F.wd / 2, F.x, w * 0.75, 0, 1),
  ], 0.3, 0.3);
}
export function glyphX(F) {
  const w = 440 * F.w;
  return G([...dg(F, F.wd / 2, F.x, w - F.wd / 2, 0, 1), ...dg(F, w - F.wd / 2, F.x, F.wd / 2, 0, 1)], 0.3, 0.3);
}
export function yRight(F, w, tailX, y) {
  return w - F.wd / 2 + ((tailX - (w - F.wd / 2)) * (F.x - y)) / (F.x - F.D);
}
export function glyphY(F) {
  const w = 440 * F.w, tailX = w * 0.3;
  return G([...dg(F, w - F.wd / 2, F.x, tailX, F.D, 1), ...dg(F, F.wd / 2, F.x, yRight(F, w, tailX, 0), 0, 1)], 0.3, 0.3);
}
export function glyphZ(F) {
  const w = 400 * F.w;
  return G([...hbTop(F, 0, w, F.x), ...hbTop(F, 0, w, F.t), ...dg(F, w - F.wd / 2, F.x - F.t, F.wd / 2, F.t, 1)], 0.6, 0.6);
}

/** LOWER[ch](F), the dictionary of recipes as one function. A character it lacks draws nothing. */
export function lower(F, ch) {
  if (ch === "a") return glyphA(F);
  if (ch === "b") return G([...vs(F, 0, 0, F.A, true, true), ...bowl(F)], 1, 0.8);
  if (ch === "c") return G(arcBand(F, 220 * F.w, F.x / 2, 220 * F.w, F.x / 2 + F.o, PI * 0.28, PI * 1.72), 0.8, 0.9);
  if (ch === "d") return G([...bowl(F), ...vs(F, 440 * F.w - F.s, 0, F.A, true, true)], 0.8, 1);
  if (ch === "e") return glyphE(F);
  if (ch === "f") return glyphF(F);
  if (ch === "g") return glyphG(F);
  if (ch === "h") return glyphH(F);
  if (ch === "i") return G([...vs(F, 0, 0, F.x, true, true), ...dot(F, 0)], 1, 1);
  if (ch === "j") return glyphJ(F);
  if (ch === "k") return glyphK(F);
  if (ch === "l") return G(vs(F, 0, 0, F.A, true, true), 1, 1);
  if (ch === "m") return glyphM(F);
  if (ch === "n") return glyphN(F);
  if (ch === "o") return G(bowl(F), 0.8, 0.8);
  if (ch === "p") return G([...vs(F, 0, F.D, F.x, true, true), ...bowl(F)], 1, 0.8);
  if (ch === "q") return G([...bowl(F), ...vs(F, 440 * F.w - F.s, F.D, F.x, true, true)], 0.8, 1);
  if (ch === "r") return glyphR(F);
  if (ch === "s") return glyphS(F);
  if (ch === "t") return glyphT(F);
  if (ch === "u") return glyphU(F);
  if (ch === "v") return glyphV(F);
  if (ch === "w") return glyphW(F);
  if (ch === "x") return glyphX(F);
  if (ch === "y") return glyphY(F);
  if (ch === "z") return glyphZ(F);
  return G(noContours(), 1, 1);
}

export function lowerFlat(F, ch) {
  const rec = lower(F, ch);
  const f = flatten(rec.c);
  return { nodes: f.nodes, ends: f.ends, l: rec.l, r: rec.r };
}
