// @ts-nocheck: Bench, read by the kit from this text
// The reference's outline primitives. Never given to a leg.

const K90 = 0.5523;
const MINUS = 45;
const DOT = 46;
const ZERO = 48;

export const near = (a, b) => Math.abs(a.x - b.x) < 1e-6 && Math.abs(a.y - b.y) < 1e-6;
// A node's type is made here alone: two lists whose items spell the same three strings in another order are two types.
const kind = (t) => (t === "OFFCURVE" ? "OFFCURVE" : t === "CURVE" ? "CURVE" : "LINE");
export const node = (x, y, type) => ({ x, y, type: kind(type) });

// The builder object is a list the helpers push onto; the function that pushes must make it (L020), so each caller
// writes its own start node.
export function lineTo(n, x, y) {
  n.push(node(x, y, "LINE"));
}

export function arcTo(n, cx, cy, rx, ry, a0, a1, h) {
  const pieces = Math.max(1, Math.ceil(Math.abs(a1 - a0) / (Math.PI / 2) - 1e-9));
  const th = (a1 - a0) / pieces;
  const k = (4 / 3) * Math.tan(th / 4) * (h / K90);
  for (let i = 0; i < pieces; i++) {
    const t0 = a0 + i * th;
    const t1 = t0 + th;
    const px0 = cx + rx * Math.cos(t0);
    const py0 = cy + ry * Math.sin(t0);
    const px1 = cx + rx * Math.cos(t1);
    const py1 = cy + ry * Math.sin(t1);
    n.push(node(px0 - k * rx * Math.sin(t0), py0 + k * ry * Math.cos(t0), "OFFCURVE"));
    n.push(node(px1 + k * rx * Math.sin(t1), py1 - k * ry * Math.cos(t1), "OFFCURVE"));
    n.push(node(px1, py1, "CURVE"));
  }
}

// done(): a closing curve node on top of the first one is dropped, and the first becomes the curve.
export function done(n) {
  const last = n[n.length - 1];
  const first = n[0];
  if (last != null && first != null) {
    if (last.type === "CURVE" && near(last, first)) {
      n.pop();
      n[0] = node(first.x, first.y, "CURVE");
    }
  }
  return n;
}

export function drawn(x, y, calls) {
  const n = [node(x, y, "LINE")];
  for (const c of calls) {
    const a = c.args;
    if (c.method === "l") lineTo(n, a[0] ?? 0, a[1] ?? 0);
    else arcTo(n, a[0] ?? 0, a[1] ?? 0, a[2] ?? 0, a[3] ?? 0, a[4] ?? 0, a[5] ?? 0, a[6] ?? 0);
  }
  return done(n);
}

export function signedArea(nodes) {
  let a = 0;
  for (let i = 0; i < nodes.length; i++) {
    const p = nodes[i];
    const q = nodes[(i + 1) % nodes.length];
    if (q != null) a += p.x * q.y - q.x * p.y;
  }
  return a;
}

export function poly(pts) {
  const nodes = [];
  for (let i = 0; i < pts.length; i++) {
    const pt = pts[i];
    nodes.push(node(pt[0] ?? 0, pt[1] ?? 0, "LINE"));
  }
  return counterClockwise(nodes);
}

// The same points turned counter-clockwise. A box and a stroke give it their nodes, not pairs: `pt[0] ?? 0` is
// refused where the pair is a literal, and a bare `pt[0]` where it is a declared list. It always makes a new growable
// list: a list that is either the literal handed in or one made here is a union no other contour joins.
function counterClockwise(nodes) {
  const turned = signedArea(nodes) < 0;
  const out = [];
  for (let i = 0; i < nodes.length; i++) {
    const p = nodes[turned ? nodes.length - 1 - i : i];
    if (p != null) out.push(p);
  }
  return out;
}

// `[...a, ...b]` of two calls. Written as a call: a list spread of a call's result is V007 under the IR verifier,
// which `npm run test:prerelease` switches on.
export function join(a, b) {
  const out = [];
  for (const x of a) out.push(x);
  for (const x of b) out.push(x);
  return out;
}

// A list of one or two made growable: literals of different lengths are different types (L014 on a shared helper).
export function one(a) {
  const out = [];
  out.push(a);
  return out;
}

export function two(a, b) {
  const out = one(a);
  out.push(b);
  return out;
}

const corner = (x, y) => node(x, y, "LINE");
export const rect = (x0, y0, x1, y1) => counterClockwise([corner(x0, y0), corner(x1, y0), corner(x1, y1), corner(x0, y1)]);
export const diag = (xa, ya, xb, yb, wd) => counterClockwise([corner(xa - wd / 2, ya), corner(xa + wd / 2, ya), corner(xb + wd / 2, yb), corner(xb - wd / 2, yb)]);

export function ring(F, cx, cy, rx, ry) {
  const irx = Math.max(rx - F.s, 2);
  const iry = Math.max(ry - F.t, 2);
  const out = [node(cx + rx, cy, "LINE")];
  arcTo(out, cx, cy, rx, ry, 0, 2 * Math.PI, F.h);
  const counter = [node(cx + irx, cy, "LINE")];
  arcTo(counter, cx, cy, irx, iry, 0, -2 * Math.PI, F.h);
  return two(done(out), done(counter));
}

export function band(F, cx, cy, rx, ry, a0, a1) {
  const irx = Math.max(rx - F.s, 2);
  const iry = Math.max(ry - F.t, 2);
  if (a1 > a0) {
    const n = [node(cx + rx * Math.cos(a0), cy + ry * Math.sin(a0), "LINE")];
    arcTo(n, cx, cy, rx, ry, a0, a1, F.h);
    lineTo(n, cx + irx * Math.cos(a1), cy + iry * Math.sin(a1));
    arcTo(n, cx, cy, irx, iry, a1, a0, F.h);
    return done(n);
  }
  const m = [node(cx + irx * Math.cos(a0), cy + iry * Math.sin(a0), "LINE")];
  arcTo(m, cx, cy, irx, iry, a0, a1, F.h);
  lineTo(m, cx + rx * Math.cos(a1), cy + ry * Math.sin(a1));
  arcTo(m, cx, cy, rx, ry, a1, a0, F.h);
  return done(m);
}

export function shift(contours, dx, dy) {
  const out = [];
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push(node(p.x + dx, p.y + dy, p.type));
    out.push(m);
  }
  return out;
}

export function shear(contours, tan) {
  const out = [];
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push(node(p.x + p.y * tan, p.y, p.type));
    out.push(m);
  }
  return out;
}

export function rot180(contours, cx, cy) {
  const out = [];
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push(node(2 * cx - p.x, 2 * cy - p.y, p.type));
    out.push(m);
  }
  return out;
}

export function bounds(contours) {
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const c of contours) {
    for (let i = 0; i < c.length; i++) {
      const p = c[i];
      if (p.type === "OFFCURVE") continue;
      x0 = Math.min(x0, p.x);
      x1 = Math.max(x1, p.x);
      y0 = Math.min(y0, p.y);
      y1 = Math.max(y1, p.y);
      if (p.type !== "CURVE") continue;
      const a = c[(i - 3 + c.length) % c.length];
      const b = c[(i - 2 + c.length) % c.length];
      const d = c[(i - 1 + c.length) % c.length];
      if (a == null || b == null || d == null) continue;
      for (let k = 1; k < 8; k++) {
        const u = k / 8;
        const v = 1 - u;
        const x = v ** 3 * a.x + 3 * v * v * u * b.x + 3 * v * u * u * d.x + u ** 3 * p.x;
        const y = v ** 3 * a.y + 3 * v * v * u * b.y + 3 * v * u * u * d.y + u ** 3 * p.y;
        x0 = Math.min(x0, x);
        x1 = Math.max(x1, x);
        y0 = Math.min(y0, y);
        y1 = Math.max(y1, y);
      }
    }
  }
  return x0 === Infinity ? { x0: 0, y0: 0, x1: 0, y1: 0 } : { x0, y0, x1, y1 };
}

export const r1 = (v) => Math.round(v * 10) / 10;
export const num = (v) => "" + r1(v);
const pair = (p) => num(p.x) + " " + num(p.y);

export function pathData(contours) {
  let d = "";
  for (const c of contours) {
    const first = c[0];
    if (first == null) continue;
    d = d + "M" + pair(first);
    let off = [];
    for (let i = 1; i < c.length; i++) {
      const p = c[i];
      if (p == null) continue;
      if (p.type === "OFFCURVE") off.push(p);
      else if (p.type === "CURVE") {
        d = d + curve(off, p);
        off = [];
      } else d = d + "L" + pair(p);
    }
    if (first.type === "CURVE") d = d + curve(off, first);
    d = d + "Z";
  }
  return d;
}

function curve(off, p) {
  const a = off[0];
  const b = off[1];
  if (a == null || b == null) return "";
  return "C" + pair(a) + " " + pair(b) + " " + pair(p);
}

// The numbers of one command: runs of sign, digits and a point, separated by spaces.
function numbers(codes, from, to) {
  const out = [];
  let m = 0;
  let scale = 1;
  let sign = 1;
  let after = false;
  let some = false;
  for (let i = from; i < to; i++) {
    const c = codes[i] ?? 0;
    if (c === MINUS) {
      sign = -1;
      some = true;
    } else if (c === DOT) after = true;
    else if (c >= ZERO && c <= ZERO + 9) {
      m = m * 10 + (c - ZERO);
      if (after) scale = scale * 10;
      some = true;
    } else if (some) {
      out.push((sign * m) / scale);
      m = 0;
      scale = 1;
      sign = 1;
      after = false;
      some = false;
    }
  }
  if (some) out.push((sign * m) / scale);
  return out;
}

const at = (v, i, type) => node(v[i] ?? 0, v[i + 1] ?? 0, type);

// One contour: its M, then its L and C commands, up to its Z.
function contourFrom(codes, from, to) {
  const head = numbers(codes, from + 1, commandAfter(codes, from, to));
  const cur = [at(head, 0, "LINE")];
  for (let i = commandAfter(codes, from, to); i < to; i = commandAfter(codes, i, to)) {
    const command = codes[i] ?? 0;
    const v = numbers(codes, i + 1, commandAfter(codes, i, to));
    if (command === 76) cur.push(at(v, 0, "LINE"));
    else if (command === 67) {
      cur.push(at(v, 0, "OFFCURVE"));
      cur.push(at(v, 2, "OFFCURVE"));
      cur.push(at(v, 4, "CURVE"));
    }
  }
  return done(cur);
}

// The place of the next command letter (M, L, C or Z) after `i`, or `to`.
function commandAfter(codes, i, to) {
  for (let j = i + 1; j < to; j++) {
    const c = codes[j] ?? 0;
    if (c === 77 || c === 76 || c === 67 || c === 90) return j;
  }
  return to;
}

export function fromPathData(d) {
  const codes = d.utf16Codes();
  const out = [];
  let from = 0;
  for (let i = 0; i < codes.length; i++) {
    if (codes[i] === 90) {
      out.push(contourFrom(codes, from, i));
      from = i + 1;
    }
  }
  return out;
}

// A nested list cannot cross a result (a growable list inside a list item), so the entries that give contours give
// every node in one list and where each contour ends; proposals.js splits them again.
export function flatten(contours) {
  const nodes = [];
  const ends = [];
  for (const c of contours) {
    for (const p of c) nodes.push(p);
    ends.push(nodes.length);
  }
  return { nodes, ends };
}

export const ringFlat = (F, cx, cy, rx, ry) => flatten(ring(F, cx, cy, rx, ry));
export const shiftFlat = (contours, dx, dy) => flatten(shift(contours, dx, dy ?? 0));
export const shearFlat = (contours, tan) => flatten(shear(contours, tan));
export const rot180Flat = (contours, cx, cy) => flatten(rot180(contours, cx, cy));
export const fromPathDataFlat = (d) => flatten(fromPathData(d));
