// Uppercase recipes (see lower.js for the shape). Heights come from F.C; widths scale with F.w.
import { PI, vs, hbTop, hbBot, hbMid, oval, arcBand, dg, halfBowl } from "./parts.js";

const G = (c, l = 1, r = 1) => ({ c, l, r });

/** The two bowls of an S (and the 3 and 8): the spine's centre line sits at `mid`. */
export function spine(F, rx, top, mid) {
  const m = mid - F.t / 2;
  const ryU = (top + F.o - m) / 2, ryL = (m + F.t + F.o) / 2;
  return { m, ryU, ryL, cu: m + ryU, cl: -F.o + ryL, rx };
}

export const UPPER = {
  A: (F) => {
    const w = 640 * F.w, by = F.C * 0.28;
    const xl = (y) => F.wd / 2 + ((w / 2 - F.wd / 2) * y) / F.C;
    return G([...dg(F, F.wd / 2, 0, w / 2, F.C), ...dg(F, w - F.wd / 2, 0, w / 2, F.C), ...hbMid(F, xl(by), w - xl(by), by)], 0.2, 0.2);
  },
  B: (F) => {
    const w = 520 * F.w, y = F.C * 0.52;
    return G([...vs(F, 0, 0, F.C, "fh"), ...halfBowl(F, 0, w, 0, y), ...halfBowl(F, 0, w * 0.94, y - F.t, F.C)], 1, 0.8);
  },
  C: (F) => {
    const rx = 310 * F.w;
    return G(arcBand(F, rx, F.C / 2, rx, F.C / 2 + F.o, PI * 0.25, PI * 1.75), 0.7, 0.9);
  },
  D: (F) => {
    const w = 570 * F.w;
    return G([...vs(F, 0, 0, F.C, "fh"), ...halfBowl(F, 0, w, 0, F.C)], 1, 0.7);
  },
  E: (F) => {
    const w = 470 * F.w;
    return G([...vs(F, 0, 0, F.C, "fh"), ...hbTop(F, 0, w, F.C), ...hbBot(F, 0, w, 0), ...hbMid(F, 0, w * 0.88, F.C * 0.5)], 1, 0.5);
  },
  F: (F) => {
    const w = 440 * F.w;
    return G([...vs(F, 0, 0, F.C, "fh"), ...hbTop(F, 0, w, F.C), ...hbMid(F, 0, w * 0.88, F.C * 0.5)], 1, 0.4);
  },
  G: (F) => {
    const rx = 320 * F.w, cy = F.C / 2;
    return G([...arcBand(F, rx, cy, rx, cy + F.o, PI * 0.27, PI * 2), ...hbTop(F, rx * 0.95, 2 * rx, cy)], 0.7, 1);
  },
  H: (F) => {
    const w = 560 * F.w;
    return G([...vs(F, 0, 0, F.C, "fh"), ...vs(F, w - F.s, 0, F.C, "fh"), ...hbMid(F, 0, w, F.C * 0.52)], 1, 1);
  },
  I: (F) => G(vs(F, 0, 0, F.C, "fh")),
  J: (F) => {
    const w = 420 * F.w, R = Math.max(w / 2, F.s + 30);
    const cy = R - F.o;
    return G([...vs(F, w - F.s, cy, F.C, "h"), ...arcBand(F, w - R, cy, R, R, 0, -PI * 0.88)], 0.6, 1);
  },
  K: (F) => {
    const w = 560 * F.w, jx = F.s + F.wd * 0.4, jy = F.C * 0.42;
    return G([
      ...vs(F, 0, 0, F.C, "fh"), ...dg(F, w - F.wd / 2, F.C, jx, jy), ...dg(F, w - F.wd / 2 + 8, 0, jx, jy, 1.2),
    ], 1, 0.4);
  },
  L: (F) => {
    const w = 420 * F.w;
    return G([...vs(F, 0, 0, F.C, "fh"), ...hbBot(F, 0, w, 0)], 1, 0.4);
  },
  M: (F) => {
    const w = 760 * F.w;
    return G([
      ...vs(F, 0, 0, F.C, "fh"), ...vs(F, w - F.s, 0, F.C, "fh"),
      ...dg(F, F.wd / 2, F.C, w / 2, 0), ...dg(F, w - F.wd / 2, F.C, w / 2, 0),
    ], 1, 1);
  },
  N: (F) => {
    const w = 580 * F.w;
    return G([...vs(F, 0, 0, F.C, "fh"), ...vs(F, w - F.s, 0, F.C, "fh"), ...dg(F, F.wd / 2, F.C, w - F.wd / 2, 0)], 1, 1);
  },
  O: (F) => G(oval(F, 0, 640 * F.w, -F.o, F.C + F.o), 0.7, 0.7),
  P: (F) => {
    const w = 510 * F.w;
    return G([...vs(F, 0, 0, F.C, "fh"), ...halfBowl(F, 0, w, F.C * 0.42, F.C)], 1, 0.6);
  },
  Q: (F) => {
    const w = 640 * F.w;
    return G([...oval(F, 0, w, -F.o, F.C + F.o), ...dg(F, w * 0.62, F.C * 0.14, w * 0.9, -F.C * 0.08)], 0.7, 0.7);
  },
  R: (F) => {
    const w = 540 * F.w, bw = 510 * F.w;
    return G([
      ...vs(F, 0, 0, F.C, "fh"), ...halfBowl(F, 0, bw, F.C * 0.42, F.C),
      ...dg(F, bw * 0.52, F.C * 0.46, w - F.wd / 2, 0),
    ], 1, 0.6);
  },
  S: (F) => {
    const p = spine(F, 290 * F.w, F.C, F.C * 0.5);
    return G([
      ...arcBand(F, p.rx, p.cu, p.rx, p.ryU, PI * 0.14, PI * 1.5),
      ...arcBand(F, p.rx, p.cl, p.rx, p.ryL, PI * 0.5, -PI * 0.86),
    ], 0.8, 0.8);
  },
  T: (F) => {
    const w = 560 * F.w;
    return G([...hbTop(F, 0, w, F.C), ...vs(F, w / 2 - F.s / 2, 0, F.C, "f")], 0.3, 0.3);
  },
  U: (F) => {
    const w = 560 * F.w, ry = Math.min(w / 2, F.C * 0.45), cy = ry - F.o;
    return G([
      ...vs(F, 0, cy, F.C, "h"), ...vs(F, w - F.s, cy, F.C, "h"),
      ...arcBand(F, w / 2, cy, w / 2, ry, PI, PI * 2),
    ], 1, 1);
  },
  V: (F) => {
    const w = 620 * F.w;
    return G([...dg(F, F.wd / 2, F.C, w / 2, 0), ...dg(F, w - F.wd / 2, F.C, w / 2, 0)], 0.2, 0.2);
  },
  W: (F) => {
    const w = 900 * F.w;
    return G([
      ...dg(F, F.wd / 2, F.C, w * 0.25, 0), ...dg(F, w / 2, F.C, w * 0.25, 0),
      ...dg(F, w / 2, F.C, w * 0.75, 0), ...dg(F, w - F.wd / 2, F.C, w * 0.75, 0),
    ], 0.2, 0.2);
  },
  X: (F) => {
    const w = 620 * F.w;
    return G([...dg(F, F.wd / 2, F.C, w - F.wd / 2, 0), ...dg(F, w - F.wd / 2, F.C, F.wd / 2, 0)], 0.2, 0.2);
  },
  Y: (F) => {
    const w = 620 * F.w, jy = F.C * 0.45;
    return G([
      ...dg(F, F.wd / 2, F.C, w / 2, jy), ...dg(F, w - F.wd / 2, F.C, w / 2, jy),
      ...vs(F, w / 2 - F.s / 2, 0, jy + F.t, "f"),
    ], 0.2, 0.2);
  },
  Z: (F) => {
    const w = 540 * F.w;
    return G([...hbTop(F, 0, w, F.C), ...hbBot(F, 0, w, 0), ...dg(F, w - F.wd / 2, F.C - F.t, F.wd / 2, F.t)], 0.6, 0.6);
  },
};
