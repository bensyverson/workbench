// Lowercase recipes: each takes the face F and gives { c: contours, l, r }, where l and r scale the side bearings
// (round sides sit closer to their neighbors than straight ones). Widths scale with F.w; heights come from F.
import { rect } from "./prims.js";
import { PI, vs, foot, hbTop, hbMid, oval, arcBand, shoulder, dg } from "./parts.js";

const G = (c, l = 1, r = 1) => ({ c, l, r });
const dot = (F, x) => [rect(x, F.x + F.s * 0.45, x + F.s, F.x + F.s * 1.45)];

// The round letters share one bowl: o's width, x-height plus overshoot above and below.
const bowl = (F, x0 = 0, x1 = 440 * F.w) => oval(F, x0, x1, -F.o, F.x + F.o);

// A hook below the baseline (j, and the single-storey g): from the stem's right edge at angle 0 round to the left.
function hook(F, cx, cy, rx, ry) {
  return arcBand(F, cx, cy, rx, ry, 0, -PI * 0.85);
}

export const LOWER = {
  a: (F) => {
    const w = 420 * F.w;
    if (!F.a2) return G([...bowl(F, 0, w), ...vs(F, w - F.s, 0, F.x, "f")], 0.8, 1);
    const cy = F.x * 0.7;
    return G([
      ...arcBand(F, w / 2, cy, w / 2, F.x + F.o - cy, PI * 0.87, 0),
      ...oval(F, w * 0.04, w, -F.o, F.x * 0.54),
      ...vs(F, w - F.s, 0, cy, "f"),
    ], 0.9, 1);
  },
  b: (F) => G([...vs(F, 0, 0, F.A, "fh"), ...bowl(F)], 1, 0.8),
  c: (F) => G(arcBand(F, 220 * F.w, F.x / 2, 220 * F.w, F.x / 2 + F.o, PI * 0.28, PI * 1.72), 0.8, 0.9),
  d: (F) => G([...bowl(F), ...vs(F, 440 * F.w - F.s, 0, F.A, "fh")], 0.8, 1),
  e: (F) => {
    const rx = 225 * F.w;
    return G([...arcBand(F, rx, F.x / 2, rx, F.x / 2 + F.o, 0, PI * 1.72), ...hbMid(F, 0, 2 * rx, F.x / 2)], 0.8, 0.9);
  },
  f: (F) => {
    const rx = 150 * F.w, ry = 140, x0 = 0;
    return G([
      ...vs(F, x0, 0, F.A - ry, "f"),
      ...arcBand(F, x0 + rx, F.A - ry, rx, ry, PI, PI * 0.2),
      ...hbTop(F, -70 * F.w, x0 + F.s + 160 * F.w, F.x),
    ], 0.7, 0.5);
  },
  g: (F) => {
    const w = 440 * F.w;
    const yh = F.D * 0.35;
    if (!F.g2) {
      return G([
        ...bowl(F, 0, w), ...vs(F, w - F.s, yh, F.x, ""),
        ...arcBand(F, w / 2, yh, w / 2, yh - F.D, 0, -PI * 0.86),
      ], 0.8, 1);
    }
    return G([
      ...oval(F, 0, w * 0.95, F.x * 0.3, F.x + F.o),
      ...oval(F, w * 0.04, w * 0.9, F.D, F.x * 0.12),
      ...vs(F, w * 0.95 - F.s, F.x * 0.1, F.x * 0.5, ""),
    ], 0.8, 0.9);
  },
  h: (F) => {
    const w = 410 * F.w;
    return G([...vs(F, 0, 0, F.A, "fh"), ...shoulder(F, 0, w), ...foot(F, w - F.s)], 1, 1);
  },
  i: (F) => G([...vs(F, 0, 0, F.x, "fh"), ...dot(F, 0)]),
  j: (F) => {
    const R = Math.max(Math.min(150, -F.D * 0.6), F.s + 30);
    const cy = F.D + R, cx = 0.9 * R;
    const xs = cx + R - F.s;
    return G([...vs(F, xs, cy, F.x, "h"), ...dot(F, xs), ...hook(F, cx, cy, R, R)], 0.5, 1);
  },
  k: (F) => {
    const w = 400 * F.w, jx = F.s + F.wd * 0.4;
    return G([
      ...vs(F, 0, 0, F.A, "fh"),
      ...dg(F, w - F.wd / 2, F.x, jx, F.x * 0.36),
      ...dg(F, w - F.wd / 2 + 6, 0, jx, F.x * 0.36, 1.2),
    ], 1, 0.6);
  },
  l: (F) => G(vs(F, 0, 0, F.A, "fh")),
  m: (F) => {
    const w = 400 * F.w;
    return G([
      ...vs(F, 0, 0, F.x, "fh"), ...shoulder(F, 0, w), ...shoulder(F, w - F.s, 2 * w - F.s),
      ...foot(F, w - F.s), ...foot(F, 2 * w - 2 * F.s),
    ], 1, 1);
  },
  n: (F) => {
    const w = 410 * F.w;
    return G([...vs(F, 0, 0, F.x, "fh"), ...shoulder(F, 0, w), ...foot(F, w - F.s)], 1, 1);
  },
  o: (F) => G(bowl(F), 0.8, 0.8),
  p: (F) => G([...vs(F, 0, F.D, F.x, "fh"), ...bowl(F)], 1, 0.8),
  q: (F) => G([...bowl(F), ...vs(F, 440 * F.w - F.s, F.D, F.x, "fh")], 0.8, 1),
  r: (F) => {
    const w = 340 * F.w;
    return G([...vs(F, 0, 0, F.x, "fh"), ...arcBand(F, w / 2, F.x * 0.55, w / 2, F.x + F.o - F.x * 0.55, PI, PI * 0.36)], 1, 0.4);
  },
  s: (F) => {
    const rx = 210 * F.w, m = F.x / 2 - F.t / 2;
    const ryU = (F.x + F.o - m) / 2, ryL = (m + F.t + F.o) / 2;
    return G([
      ...arcBand(F, rx, m + ryU, rx, ryU, PI * 0.14, PI * 1.5),
      ...arcBand(F, rx, -F.o + ryL, rx, ryL, PI * 0.5, -PI * 0.86),
    ], 0.8, 0.8);
  },
  t: (F) => {
    const top = F.x + (F.A - F.x) * 0.6, R = 150, rx = 150 * F.w;
    return G([
      ...vs(F, 0, R * 0.9 - F.o, top, "h"),
      ...arcBand(F, rx, R - F.o, rx, R, PI, PI * 1.78),
      ...hbTop(F, -70 * F.w, F.s + 190 * F.w, F.x),
    ], 0.6, 0.5);
  },
  u: (F) => {
    const w = 410 * F.w, cy = F.x * 0.45;
    return G([
      ...vs(F, 0, cy, F.x, "h"), ...vs(F, w - F.s, 0, F.x, "fh"),
      ...arcBand(F, w / 2, cy, w / 2, cy + F.o, PI, PI * 2),
    ], 1, 1);
  },
  v: (F) => {
    const w = 440 * F.w;
    return G([...dg(F, F.wd / 2, F.x, w / 2, 0), ...dg(F, w - F.wd / 2, F.x, w / 2, 0)], 0.3, 0.3);
  },
  w: (F) => {
    const w = 680 * F.w;
    return G([
      ...dg(F, F.wd / 2, F.x, w * 0.25, 0), ...dg(F, w / 2, F.x, w * 0.25, 0),
      ...dg(F, w / 2, F.x, w * 0.75, 0), ...dg(F, w - F.wd / 2, F.x, w * 0.75, 0),
    ], 0.3, 0.3);
  },
  x: (F) => {
    const w = 440 * F.w;
    return G([...dg(F, F.wd / 2, F.x, w - F.wd / 2, 0), ...dg(F, w - F.wd / 2, F.x, F.wd / 2, 0)], 0.3, 0.3);
  },
  y: (F) => {
    const w = 440 * F.w, tailX = w * 0.3;
    const xr = (y) => w - F.wd / 2 + ((tailX - (w - F.wd / 2)) * (F.x - y)) / (F.x - F.D);
    return G([...dg(F, w - F.wd / 2, F.x, tailX, F.D), ...dg(F, F.wd / 2, F.x, xr(0), 0)], 0.3, 0.3);
  },
  z: (F) => {
    const w = 400 * F.w;
    return G([...hbTop(F, 0, w, F.x), ...hbTop(F, 0, w, F.t), ...dg(F, w - F.wd / 2, F.x - F.t, F.wd / 2, F.t)], 0.6, 0.6);
  },
};
