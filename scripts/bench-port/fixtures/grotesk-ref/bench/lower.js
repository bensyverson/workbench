// @ts-nocheck: Bench, read by the kit from this text
// The reference's lowercase recipes: the dictionary of functions is one function that branches on the character.
// Never given to a leg.
import { rect, flatten, one, join } from "./prims.js";
import { PI, vs, foot, hbTop, hbMid, oval, arcBand, shoulder, dg } from "./parts.js";

export const glyph = (c, l, r) => ({ c, l, r });
const dot = (F, x) => one(rect(x, F.x + F.s * 0.45, x + F.s, F.x + F.s * 1.45));
const bowl = (F, x0, x1) => oval(F, x0, x1, -F.o, F.x + F.o);
const hook = (F, cx, cy, rx, ry) => arcBand(F, cx, cy, rx, ry, 0, -PI * 0.85);
const arch = (F, x0, x1) => shoulder(F, x0, x1, F.x * 0.55);

function letterA(F) {
  const w = 420 * F.w;
  if (!F.a2) return glyph(join(bowl(F, 0, w), vs(F, w - F.s, 0, F.x, "f")), 0.8, 1);
  const cy = F.x * 0.7;
  return glyph(join(join(arcBand(F, w / 2, cy, w / 2, F.x + F.o - cy, PI * 0.87, 0), oval(F, w * 0.04, w, -F.o, F.x * 0.54)), vs(F, w - F.s, 0, cy, "f")), 0.9, 1);
}

function letterG(F) {
  const w = 440 * F.w;
  const yh = F.D * 0.35;
  if (!F.g2) {
    return glyph(join(join(bowl(F, 0, w), vs(F, w - F.s, yh, F.x, "")), arcBand(F, w / 2, yh, w / 2, yh - F.D, 0, -PI * 0.86)), 0.8, 1);
  }
  return glyph(join(join(oval(F, 0, w * 0.95, F.x * 0.3, F.x + F.o), oval(F, w * 0.04, w * 0.9, F.D, F.x * 0.12)), vs(F, w * 0.95 - F.s, F.x * 0.1, F.x * 0.5, "")), 0.8, 0.9);
}

export function lower(F, ch) {
  if (ch === "a") return letterA(F);
  if (ch === "b") {
    return glyph(join(vs(F, 0, 0, F.A, "fh"), bowl(F, 0, 440 * F.w)), 1, 0.8);
  }
  if (ch === "c") {
    return glyph(arcBand(F, 220 * F.w, F.x / 2, 220 * F.w, F.x / 2 + F.o, PI * 0.28, PI * 1.72), 0.8, 0.9);
  }
  if (ch === "d") {
    return glyph(join(bowl(F, 0, 440 * F.w), vs(F, 440 * F.w - F.s, 0, F.A, "fh")), 0.8, 1);
  }
  if (ch === "e") {
    const rx = 225 * F.w;
    return glyph(join(arcBand(F, rx, F.x / 2, rx, F.x / 2 + F.o, 0, PI * 1.72), hbMid(F, 0, 2 * rx, F.x / 2)), 0.8, 0.9);
  }
  if (ch === "f") {
    const rx = 150 * F.w;
    const ry = 140;
    const x0 = 0;
    return glyph(join(join(vs(F, x0, 0, F.A - ry, "f"), arcBand(F, x0 + rx, F.A - ry, rx, ry, PI, PI * 0.2)), hbTop(F, -70 * F.w, x0 + F.s + 160 * F.w, F.x)), 0.7, 0.5);
  }
  if (ch === "g") {
    return letterG(F);
  }
  if (ch === "h") {
    const w = 410 * F.w;
    return glyph(join(join(vs(F, 0, 0, F.A, "fh"), arch(F, 0, w)), foot(F, w - F.s)), 1, 1);
  }
  if (ch === "i") {
    return glyph(join(vs(F, 0, 0, F.x, "fh"), dot(F, 0)), 1, 1);
  }
  if (ch === "j") {
    const R = Math.max(Math.min(150, -F.D * 0.6), F.s + 30);
    const cy = F.D + R;
    const cx = 0.9 * R;
    const xs = cx + R - F.s;
    return glyph(join(join(vs(F, xs, cy, F.x, "h"), dot(F, xs)), hook(F, cx, cy, R, R)), 0.5, 1);
  }
  if (ch === "k") {
    const w = 400 * F.w;
    const jx = F.s + F.wd * 0.4;
    return glyph(join(join(vs(F, 0, 0, F.A, "fh"), dg(F, w - F.wd / 2, F.x, jx, F.x * 0.36, 1)), dg(F, w - F.wd / 2 + 6, 0, jx, F.x * 0.36, 1.2)), 1, 0.6);
  }
  if (ch === "l") {
    return glyph(vs(F, 0, 0, F.A, "fh"), 1, 1);
  }
  if (ch === "m") {
    const w = 400 * F.w;
    return glyph(join(join(join(join(vs(F, 0, 0, F.x, "fh"), arch(F, 0, w)), arch(F, w - F.s, 2 * w - F.s)), foot(F, w - F.s)), foot(F, 2 * w - 2 * F.s)), 1, 1);
  }
  if (ch === "n") {
    const w = 410 * F.w;
    return glyph(join(join(vs(F, 0, 0, F.x, "fh"), arch(F, 0, w)), foot(F, w - F.s)), 1, 1);
  }
  if (ch === "o") {
    return glyph(bowl(F, 0, 440 * F.w), 0.8, 0.8);
  }
  if (ch === "p") {
    return glyph(join(vs(F, 0, F.D, F.x, "fh"), bowl(F, 0, 440 * F.w)), 1, 0.8);
  }
  if (ch === "q") {
    return glyph(join(bowl(F, 0, 440 * F.w), vs(F, 440 * F.w - F.s, F.D, F.x, "fh")), 0.8, 1);
  }
  if (ch === "r") {
    const w = 340 * F.w;
    return glyph(join(vs(F, 0, 0, F.x, "fh"), arcBand(F, w / 2, F.x * 0.55, w / 2, F.x + F.o - F.x * 0.55, PI, PI * 0.36)), 1, 0.4);
  }
  if (ch === "s") {
    const rx = 210 * F.w;
    const m = F.x / 2 - F.t / 2;
    const ryU = (F.x + F.o - m) / 2;
    const ryL = (m + F.t + F.o) / 2;
    return glyph(join(arcBand(F, rx, m + ryU, rx, ryU, PI * 0.14, PI * 1.5), arcBand(F, rx, -F.o + ryL, rx, ryL, PI * 0.5, -PI * 0.86)), 0.8, 0.8);
  }
  if (ch === "t") {
    const top = F.x + (F.A - F.x) * 0.6;
    const R = 150;
    const rx = 150 * F.w;
    return glyph(join(join(vs(F, 0, R * 0.9 - F.o, top, "h"), arcBand(F, rx, R - F.o, rx, R, PI, PI * 1.78)), hbTop(F, -70 * F.w, F.s + 190 * F.w, F.x)), 0.6, 0.5);
  }
  if (ch === "u") {
    const w = 410 * F.w;
    const cy = F.x * 0.45;
    return glyph(join(join(vs(F, 0, cy, F.x, "h"), vs(F, w - F.s, 0, F.x, "fh")), arcBand(F, w / 2, cy, w / 2, cy + F.o, PI, PI * 2)), 1, 1);
  }
  if (ch === "v") {
    const w = 440 * F.w;
    return glyph(join(dg(F, F.wd / 2, F.x, w / 2, 0, 1), dg(F, w - F.wd / 2, F.x, w / 2, 0, 1)), 0.3, 0.3);
  }
  if (ch === "w") {
    const w = 680 * F.w;
    return glyph(join(join(join(dg(F, F.wd / 2, F.x, w * 0.25, 0, 1), dg(F, w / 2, F.x, w * 0.25, 0, 1)), dg(F, w / 2, F.x, w * 0.75, 0, 1)), dg(F, w - F.wd / 2, F.x, w * 0.75, 0, 1)), 0.3, 0.3);
  }
  if (ch === "x") {
    const w = 440 * F.w;
    return glyph(join(dg(F, F.wd / 2, F.x, w - F.wd / 2, 0, 1), dg(F, w - F.wd / 2, F.x, F.wd / 2, 0, 1)), 0.3, 0.3);
  }
  if (ch === "y") {
    const w = 440 * F.w;
    const tailX = w * 0.3;
    const xr = w - F.wd / 2 + ((tailX - (w - F.wd / 2)) * (F.x - 0)) / (F.x - F.D);
    return glyph(join(dg(F, w - F.wd / 2, F.x, tailX, F.D, 1), dg(F, F.wd / 2, F.x, xr, 0, 1)), 0.3, 0.3);
  }
  const w = 400 * F.w;
  return glyph(join(join(hbTop(F, 0, w, F.x), hbTop(F, 0, w, F.t)), dg(F, w - F.wd / 2, F.x - F.t, F.wd / 2, F.t, 1)), 0.6, 0.6);
}

export function lowerFlat(F, ch) {
  const g = lower(F, ch);
  const f = flatten(g.c);
  return { nodes: f.nodes, ends: f.ends, l: g.l, r: g.r };
}
