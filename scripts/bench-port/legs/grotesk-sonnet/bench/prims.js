// Outline primitives (original/prims.js).
export const K90 = 0.5523;

export const near = (a, b) => Math.abs(a.x - b.x) < 1e-6 && Math.abs(a.y - b.y) < 1e-6;

/** The node type as the full three-way enum (a literal alone would type a list as that one literal). */
export function kind(k) {
  return k === 0 ? "LINE" : k === 1 ? "CURVE" : "OFFCURVE";
}
export function node(x, y, k) {
  return { x, y, type: kind(k) };
}

/** An empty list of contours (a lone push types it, since an empty literal that nothing pushes onto has no type). */
export function noContours() {
  const out = [pathStart(0, 0)];
  out.pop();
  return out;
}

/** A list of contours as one list of nodes and where each contour ends: what a result with no contour input can be. */
export function flatten(contours) {
  const nodes = pathStart(0, 0);
  nodes.pop();
  const ends = [0];
  ends.pop();
  for (const c of contours) {
    for (const p of c) nodes.push(p);
    ends.push(nodes.length);
  }
  return { nodes, ends };
}

// A path under construction is a growable list of nodes; l, arc and done are functions on it.
export function pathStart(x, y) {
  const n = [];
  n.push(node(x, y, 0));
  return n;
}
export function lineTo(n, px, py) {
  n.push(node(px, py, 0));
  return n;
}
/** An elliptic arc about (cx, cy) from angle a0 to a1; h is the handle ratio of a quarter. */
export function arcTo(n, cx, cy, rx, ry, a0, a1, h) {
  const pieces = Math.max(1, Math.ceil(Math.abs(a1 - a0) / (Math.PI / 2) - 1e-9));
  const th = (a1 - a0) / pieces;
  const k = (4 / 3) * Math.tan(th / 4) * (h / K90);
  for (let i = 0; i < pieces; i++) {
    const t0 = a0 + i * th;
    const t1 = t0 + th;
    const px0 = cx + rx * Math.cos(t0), py0 = cy + ry * Math.sin(t0);
    const px1 = cx + rx * Math.cos(t1), py1 = cy + ry * Math.sin(t1);
    n.push(node(px0 - k * rx * Math.sin(t0), py0 + k * ry * Math.cos(t0), 2));
    n.push(node(px1 + k * rx * Math.sin(t1), py1 - k * ry * Math.cos(t1), 2));
    n.push(node(px1, py1, 1));
  }
  return n;
}
export function done(n) {
  const first = n[0];
  const last = n[n.length - 1];
  if (first != null && last != null && last.type === "CURVE" && near(last, first)) {
    n.pop();
    n[0] = node(first.x, first.y, 1);
  }
  return n;
}

/** The entry `path`: a start point and the builder calls as data. */
export function path(x, y, calls) {
  const n = pathStart(x, y);
  for (const call of calls) {
    const a = call.args;
    if (call.method === "l") lineTo(n, a[0] ?? NaN, a[1] ?? NaN);
    else arcTo(n, a[0] ?? NaN, a[1] ?? NaN, a[2] ?? NaN, a[3] ?? NaN, a[4] ?? NaN, a[5] ?? NaN, a[6] ?? NaN);
  }
  return done(n);
}

export function signedArea(nodes) {
  let a = 0;
  for (let i = 0; i < nodes.length; i++) {
    const p = nodes[i];
    const q = nodes[(i + 1) % nodes.length] ?? p;
    a += p.x * q.y - q.x * p.y;
  }
  return a;
}

/** The nodes made counter-clockwise, whatever order they came in. */
export function orient(nodes) {
  if (!(signedArea(nodes) < 0)) return nodes;
  const rev = [];
  for (let i = nodes.length - 1; i >= 0; i--) rev.push(nodes[i] ?? node(NaN, NaN, 0));
  return rev;
}

/** A polygon from points. */
export function poly(pts) {
  const nodes = [];
  for (const pt of pts) nodes.push(node(pt[0] ?? NaN, pt[1] ?? NaN, 0));
  return orient(nodes);
}

/** Four corners as a polygon. */
export function quad(xa, ya, xb, yb, xc, yc, xd, yd) {
  const nodes = pathStart(xa, ya);
  lineTo(nodes, xb, yb);
  lineTo(nodes, xc, yc);
  lineTo(nodes, xd, yd);
  return orient(nodes);
}

export function rect(x0, y0, x1, y1) {
  return quad(x0, y0, x1, y0, x1, y1, x0, y1);
}

/** A stroke between two centre points, with flat horizontal ends of width wd. */
export function diag(xa, ya, xb, yb, wd) {
  return quad(xa - wd / 2, ya, xa + wd / 2, ya, xb + wd / 2, yb, xb - wd / 2, yb);
}

export function ringFlat(F, cx, cy, rx, ry) {
  return flatten(ring(F, cx, cy, rx, ry));
}

/** An elliptic ring: the outline then its counter. */
export function ring(F, cx, cy, rx, ry) {
  const irx = Math.max(rx - F.s, 2), iry = Math.max(ry - F.t, 2);
  const out = noContours();
  const outer = pathStart(cx + rx, cy);
  arcTo(outer, cx, cy, rx, ry, 0, 2 * Math.PI, F.h);
  done(outer);
  out.push(outer);
  const inner = pathStart(cx + irx, cy);
  arcTo(inner, cx, cy, irx, iry, 0, -2 * Math.PI, F.h);
  done(inner);
  out.push(inner);
  return out;
}

export function ellipseAt(cx, cy, r, q, a) {
  return { x: cx + r * Math.cos(a), y: cy + q * Math.sin(a) };
}

export function band(F, cx, cy, rx, ry, a0, a1) {
  const irx = Math.max(rx - F.s, 2), iry = Math.max(ry - F.t, 2);
  if (a1 > a0) {
    const o = ellipseAt(cx, cy, rx, ry, a0);
    const i = ellipseAt(cx, cy, irx, iry, a1);
    const n = pathStart(o.x, o.y);
    arcTo(n, cx, cy, rx, ry, a0, a1, F.h);
    lineTo(n, i.x, i.y);
    arcTo(n, cx, cy, irx, iry, a1, a0, F.h);
    return done(n);
  }
  const i = ellipseAt(cx, cy, irx, iry, a0);
  const o = ellipseAt(cx, cy, rx, ry, a1);
  const n = pathStart(i.x, i.y);
  arcTo(n, cx, cy, irx, iry, a0, a1, F.h);
  lineTo(n, o.x, o.y);
  arcTo(n, cx, cy, rx, ry, a1, a0, F.h);
  return done(n);
}

// bounds and pathData take lists typed by their signatures; the library's own lists are grown. A helper's parameter
// has one type in one program, so those entries copy what they are handed into a grown list and call the shared helper.
// Every node of a grown list is made by `node` (through `moved`): a node written as a literal in the same shape was
// refused as a second type, although both print the same.
export function moved(x, y, type) {
  return node(x, y, type === "LINE" ? 0 : type === "CURVE" ? 1 : 2);
}

export function grown(contours) {
  const out = [];
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push(moved(p.x, p.y, p.type));
    out.push(m);
  }
  return out;
}

/** An empty copy of a list of contours that came in with a declared type. A list of grown lists is refused as a
 * result unless the outer list started as such a copy. */
export function emptied(contours) {
  const out = [...contours];
  for (let i = 0; i < contours.length; i++) out.pop();
  return out;
}

/** Slides every contour by (dx, d). */
export function slide(contours, dx, d) {
  const out = noContours();
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push(moved(p.x + dx, p.y + d, p.type));
    out.push(m);
  }
  return out;
}

/** The slant: x moves by y * tan(angle), about the baseline. */
export function slant(contours, tan) {
  const out = noContours();
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push(moved(p.x + p.y * tan, p.y, p.type));
    out.push(m);
  }
  return out;
}

/** Turns every contour half way round the point (cx, cy). */
export function turn(contours, cx, cy) {
  const out = noContours();
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push(moved(2 * cx - p.x, 2 * cy - p.y, p.type));
    out.push(m);
  }
  return out;
}

export function shift(contours, dx, dy) {
  const out = emptied(contours);
  for (const c of slide(grown(contours), dx, dy ?? 0)) out.push(c);
  return out;
}

export function shear(contours, tan) {
  const out = emptied(contours);
  for (const c of slant(grown(contours), tan)) out.push(c);
  return out;
}

export function rot180(contours, cx, cy) {
  const out = emptied(contours);
  for (const c of turn(grown(contours), cx, cy)) out.push(c);
  return out;
}

export function see(b, x, y) {
  return { x0: Math.min(b.x0, x), y0: Math.min(b.y0, y), x1: Math.max(b.x1, x), y1: Math.max(b.y1, y) };
}

/** The box of the drawn outline, curves sampled. */
export function boundsOf(contours) {
  let box = { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity };
  for (const c of contours) {
    for (let i = 0; i < c.length; i++) {
      const p = c[i];
      if (p.type === "OFFCURVE") continue;
      box = see(box, p.x, p.y);
      if (p.type !== "CURVE") continue;
      const a = c[(i - 3 + c.length) % c.length] ?? p;
      const b = c[(i - 2 + c.length) % c.length] ?? p;
      const d = c[(i - 1 + c.length) % c.length] ?? p;
      for (let k = 1; k < 8; k++) {
        const u = k / 8, v = 1 - u;
        box = see(box, v ** 3 * a.x + 3 * v * v * u * b.x + 3 * v * u * u * d.x + u ** 3 * p.x, v ** 3 * a.y + 3 * v * v * u * b.y + 3 * v * u * u * d.y + u ** 3 * p.y);
      }
    }
  }
  return box.x0 === Infinity ? { x0: 0, y0: 0, x1: 0, y1: 0 } : box;
}

export function bounds(contours) {
  return boundsOf(grown(contours));
}
