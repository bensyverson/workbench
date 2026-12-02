// Digits and the few marks the face covers, and the .notdef. Digits are lining: they stand cap-height tall.
import { rect, rot180 } from "./prims.js";
import { PI, vs, foot, hbTop, hbBot, hbMid, oval, arcBand, dg } from "./parts.js";
import { spine } from "./upper.js";

const G = (c, l = 1, r = 1, adv) => ({ c, l, r, adv });

// A 6 is a ring below and a long curve over it; a 9 is the 6 turned half way round.
const six = (F, w) => [...oval(F, 0, w, -F.o, F.C * 0.62), ...arcBand(F, w / 2, F.C / 2, w / 2, F.C / 2 + F.o, PI * 0.3, PI)];

export const DIGITS = {
  0: (F) => G(oval(F, 0, 500 * F.w, -F.o, F.C + F.o), 0.8, 0.8),
  1: (F) => {
    const x0 = 170 * F.w;
    return G([...vs(F, x0, 0, F.C, ""), ...foot(F, x0), ...dg(F, x0 + F.wd / 2, F.C, F.wd / 2, F.C - 170)], 0.8, 1);
  },
  2: (F) => {
    const w = 480 * F.w, ry = F.C * 0.3 + F.o, cy = F.C + F.o - ry;
    const ex = w / 2 + (w / 2 - F.s / 2) * Math.cos(-PI * 0.28), ey = cy + (ry - F.t / 2) * Math.sin(-PI * 0.28);
    return G([...arcBand(F, w / 2, cy, w / 2, ry, PI * 0.9, -PI * 0.28), ...dg(F, ex, ey, F.wd / 2, F.t, 1.25), ...hbBot(F, 0, w, 0)], 0.8, 0.8);
  },
  3: (F) => {
    const p = spine(F, 230 * F.w, F.C, F.C * 0.53);
    const rl = p.rx * 1.06;
    return G([
      ...arcBand(F, p.rx, p.cu, p.rx, p.ryU, PI * 0.86, -PI * 0.5),
      ...arcBand(F, rl, p.cl, rl, p.ryL, PI * 0.5, -PI * 0.86),
    ], 0.8, 0.8);
  },
  4: (F) => {
    const w = 520 * F.w, sx = w * 0.66, by = F.C * 0.26;
    return G([...vs(F, sx, 0, F.C, ""), ...dg(F, sx + F.s / 2, F.C, F.wd / 2, by + F.t), ...hbBot(F, 0, w, by)], 0.5, 0.7);
  },
  5: (F) => {
    const w = 460 * F.w, cy = F.C * 0.36, ry = cy + F.o;
    return G([
      ...hbTop(F, F.s * 0.2, w * 0.95, F.C), ...vs(F, F.s * 0.2, cy + ry * 0.6, F.C, ""),
      ...arcBand(F, w / 2, cy, w / 2, ry, PI * 0.8, -PI * 0.84),
    ], 0.8, 0.8);
  },
  6: (F) => G(six(F, 470 * F.w), 0.8, 0.8),
  7: (F) => {
    const w = 460 * F.w;
    return G([...hbTop(F, 0, w, F.C), ...dg(F, w - F.wd / 2, F.C - F.t, w * 0.3, 0)], 0.6, 0.6);
  },
  8: (F) => {
    const w = 480 * F.w;
    return G([...oval(F, w * 0.07, w * 0.93, F.C * 0.5 - F.t / 2, F.C + F.o), ...oval(F, 0, w, -F.o, F.C * 0.54)], 0.8, 0.8);
  },
  9: (F) => {
    const w = 470 * F.w;
    return G(rot180(six(F, w), w / 2, F.C / 2), 0.8, 0.8);
  },
};

export const MARKS = {
  " ": (F) => G([], 1, 1, 230 * F.w),
  ".": (F) => G([rect(0, 0, F.s * 1.15, F.s * 1.15)], 1.2, 1.2),
  ",": (F) => G([rect(0, 0, F.s * 1.15, F.s * 1.15), ...dg(F, F.s * 0.5, 0, F.s * 0.05, -F.s * 1.3)], 1.2, 1.2),
  "-": (F) => G(hbMid(F, 0, 260 * F.w, F.x * 0.46), 1, 1),
  ":": (F) => G([rect(0, 0, F.s * 1.15, F.s * 1.15), rect(0, F.x - F.s * 1.15, F.s * 1.15, F.x)], 1.2, 1.2),
  "!": (F) => G([...vs(F, 0, F.C * 0.3, F.C, ""), rect(0, 0, F.s, F.s)], 1.2, 1.2),
  "'": (F) => G(vs(F, 0, F.C * 0.62, F.C, ""), 1.2, 1.2),
};

/** The box a missing character is drawn as: an outline with a counter, cap-height tall. */
export function notdef(F) {
  const w = 480 * F.w, e = Math.min(F.s, 50);
  const hole = [[e, e], [e, F.C - e], [w - e, F.C - e], [w - e, e]].map(([x, y]) => ({ x, y, type: "LINE" }));
  return G([rect(0, 0, w, F.C), hole], 1, 1);
}
