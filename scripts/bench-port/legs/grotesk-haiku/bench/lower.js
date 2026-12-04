// Lowercase recipes: each takes the face F and gives { c: contours, l, r }, where l and r scale the side bearings.
import { PI, G, rect, vs, foot, hbTop, hbMid, oval, arcBand, shoulder, dg } from "./parts.js";

function dot(F, x) { return [rect(x, F.x + F.s * 0.45, x + F.s, F.x + F.s * 1.45)]; }

// The round letters share one bowl: x0..x1, x-height plus overshoot above and below.
function bowl(F, x0, x1) { return oval(F, x0, x1, -F.o, F.x + F.o); }

// A hook below the baseline (j): from the stem's right edge at angle 0 round to the left.
function hook(F, cx, cy, rx, ry) { return arcBand(F, cx, cy, rx, ry, 0, -PI * 0.85); }

function low_a(F) {
  const w = 420 * F.w;
  if (!F.a2) return G([...bowl(F, 0, w), ...vs(F, w - F.s, 0, F.x, true, false)], 0.8, 1);
  const cy = F.x * 0.7;
  return G([
    ...arcBand(F, w / 2, cy, w / 2, F.x + F.o - cy, PI * 0.87, 0),
    ...oval(F, w * 0.04, w, -F.o, F.x * 0.54),
    ...vs(F, w - F.s, 0, cy, true, false),
  ], 0.9, 1);
}
function low_b(F) { return G([...vs(F, 0, 0, F.A, true, true), ...bowl(F, 0, 440 * F.w)], 1, 0.8); }
function low_c(F) { return G(arcBand(F, 220 * F.w, F.x / 2, 220 * F.w, F.x / 2 + F.o, PI * 0.28, PI * 1.72), 0.8, 0.9); }
function low_d(F) { return G([...bowl(F, 0, 440 * F.w), ...vs(F, 440 * F.w - F.s, 0, F.A, true, true)], 0.8, 1); }
function low_e(F) {
  const rx = 225 * F.w;
  return G([...arcBand(F, rx, F.x / 2, rx, F.x / 2 + F.o, 0, PI * 1.72), ...hbMid(F, 0, 2 * rx, F.x / 2)], 0.8, 0.9);
}
function low_f(F) {
  const rx = 150 * F.w, ry = 140, x0 = 0;
  return G([
    ...vs(F, x0, 0, F.A - ry, true, false),
    ...arcBand(F, x0 + rx, F.A - ry, rx, ry, PI, PI * 0.2),
    ...hbTop(F, -70 * F.w, x0 + F.s + 160 * F.w, F.x),
  ], 0.7, 0.5);
}
function low_g(F) {
  const w = 440 * F.w;
  const yh = F.D * 0.35;
  if (!F.g2) {
    return G([
      ...bowl(F, 0, w), ...vs(F, w - F.s, yh, F.x, false, false),
      ...arcBand(F, w / 2, yh, w / 2, yh - F.D, 0, -PI * 0.86),
    ], 0.8, 1);
  }
  return G([
    ...oval(F, 0, w * 0.95, F.x * 0.3, F.x + F.o),
    ...oval(F, w * 0.04, w * 0.9, F.D, F.x * 0.12),
    ...vs(F, w * 0.95 - F.s, F.x * 0.1, F.x * 0.5, false, false),
  ], 0.8, 0.9);
}
function low_h(F) {
  const w = 410 * F.w;
  return G([...vs(F, 0, 0, F.A, true, true), ...shoulder(F, 0, w), ...foot(F, w - F.s, 0)], 1, 1);
}
function low_i(F) { return G([...vs(F, 0, 0, F.x, true, true), ...dot(F, 0)], 1, 1); }
function low_j(F) {
  const R = Math.max(Math.min(150, -F.D * 0.6), F.s + 30);
  const cy = F.D + R, cx = 0.9 * R;
  const xs = cx + R - F.s;
  return G([...vs(F, xs, cy, F.x, false, true), ...dot(F, xs), ...hook(F, cx, cy, R, R)], 0.5, 1);
}
function low_k(F) {
  const w = 400 * F.w, jx = F.s + F.wd * 0.4;
  return G([
    ...vs(F, 0, 0, F.A, true, true),
    ...dg(F, w - F.wd / 2, F.x, jx, F.x * 0.36, 1),
    ...dg(F, w - F.wd / 2 + 6, 0, jx, F.x * 0.36, 1.2),
  ], 1, 0.6);
}
function low_l(F) { return G(vs(F, 0, 0, F.A, true, true), 1, 1); }
function low_m(F) {
  const w = 400 * F.w;
  return G([
    ...vs(F, 0, 0, F.x, true, true), ...shoulder(F, 0, w), ...shoulder(F, w - F.s, 2 * w - F.s),
    ...foot(F, w - F.s, 0), ...foot(F, 2 * w - 2 * F.s, 0),
  ], 1, 1);
}
function low_n(F) {
  const w = 410 * F.w;
  return G([...vs(F, 0, 0, F.x, true, true), ...shoulder(F, 0, w), ...foot(F, w - F.s, 0)], 1, 1);
}
function low_o(F) { return G(bowl(F, 0, 440 * F.w), 0.8, 0.8); }
function low_p(F) { return G([...vs(F, 0, F.D, F.x, true, true), ...bowl(F, 0, 440 * F.w)], 1, 0.8); }
function low_q(F) { return G([...bowl(F, 0, 440 * F.w), ...vs(F, 440 * F.w - F.s, F.D, F.x, true, true)], 0.8, 1); }
function low_r(F) {
  const w = 340 * F.w;
  return G([...vs(F, 0, 0, F.x, true, true), ...arcBand(F, w / 2, F.x * 0.55, w / 2, F.x + F.o - F.x * 0.55, PI, PI * 0.36)], 1, 0.4);
}
function low_s(F) {
  const rx = 210 * F.w, m = F.x / 2 - F.t / 2;
  const ryU = (F.x + F.o - m) / 2, ryL = (m + F.t + F.o) / 2;
  return G([
    ...arcBand(F, rx, m + ryU, rx, ryU, PI * 0.14, PI * 1.5),
    ...arcBand(F, rx, -F.o + ryL, rx, ryL, PI * 0.5, -PI * 0.86),
  ], 0.8, 0.8);
}
function low_t(F) {
  const top = F.x + (F.A - F.x) * 0.6, R = 150, rx = 150 * F.w;
  return G([
    ...vs(F, 0, R * 0.9 - F.o, top, false, true),
    ...arcBand(F, rx, R - F.o, rx, R, PI, PI * 1.78),
    ...hbTop(F, -70 * F.w, F.s + 190 * F.w, F.x),
  ], 0.6, 0.5);
}
function low_u(F) {
  const w = 410 * F.w, cy = F.x * 0.45;
  return G([
    ...vs(F, 0, cy, F.x, false, true), ...vs(F, w - F.s, 0, F.x, true, true),
    ...arcBand(F, w / 2, cy, w / 2, cy + F.o, PI, PI * 2),
  ], 1, 1);
}
function low_v(F) {
  const w = 440 * F.w;
  return G([...dg(F, F.wd / 2, F.x, w / 2, 0, 1), ...dg(F, w - F.wd / 2, F.x, w / 2, 0, 1)], 0.3, 0.3);
}
function low_w(F) {
  const w = 680 * F.w;
  return G([
    ...dg(F, F.wd / 2, F.x, w * 0.25, 0, 1), ...dg(F, w / 2, F.x, w * 0.25, 0, 1),
    ...dg(F, w / 2, F.x, w * 0.75, 0, 1), ...dg(F, w - F.wd / 2, F.x, w * 0.75, 0, 1),
  ], 0.3, 0.3);
}
function low_x(F) {
  const w = 440 * F.w;
  return G([...dg(F, F.wd / 2, F.x, w - F.wd / 2, 0, 1), ...dg(F, w - F.wd / 2, F.x, F.wd / 2, 0, 1)], 0.3, 0.3);
}
function low_y(F) {
  const w = 440 * F.w, tailX = w * 0.3;
  const xr0 = w - F.wd / 2 + ((tailX - (w - F.wd / 2)) * F.x) / (F.x - F.D);
  return G([...dg(F, w - F.wd / 2, F.x, tailX, F.D, 1), ...dg(F, F.wd / 2, F.x, xr0, 0, 1)], 0.3, 0.3);
}
function low_z(F) {
  const w = 400 * F.w;
  return G([...hbTop(F, 0, w, F.x), ...hbTop(F, 0, w, F.t), ...dg(F, w - F.wd / 2, F.x - F.t, F.wd / 2, F.t, 1)], 0.6, 0.6);
}

// LOWER[ch](F) for the 26 lowercase letters.
export function lowerOf(F, ch) {
  if (ch === "a") return low_a(F);
  if (ch === "b") return low_b(F);
  if (ch === "c") return low_c(F);
  if (ch === "d") return low_d(F);
  if (ch === "e") return low_e(F);
  if (ch === "f") return low_f(F);
  if (ch === "g") return low_g(F);
  if (ch === "h") return low_h(F);
  if (ch === "i") return low_i(F);
  if (ch === "j") return low_j(F);
  if (ch === "k") return low_k(F);
  if (ch === "l") return low_l(F);
  if (ch === "m") return low_m(F);
  if (ch === "n") return low_n(F);
  if (ch === "o") return low_o(F);
  if (ch === "p") return low_p(F);
  if (ch === "q") return low_q(F);
  if (ch === "r") return low_r(F);
  if (ch === "s") return low_s(F);
  if (ch === "t") return low_t(F);
  if (ch === "u") return low_u(F);
  if (ch === "v") return low_v(F);
  if (ch === "w") return low_w(F);
  if (ch === "x") return low_x(F);
  if (ch === "y") return low_y(F);
  return low_z(F);
}
