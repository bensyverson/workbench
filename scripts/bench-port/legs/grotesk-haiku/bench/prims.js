// Outline primitives. A contour is a closed list of nodes { x, y, type }, y up, as a .glyphs file lists them.
const K90 = 0.5523;
export const NONE = { x: 0, y: 0, type: "LINE" };

export const near = (a, b) => Math.abs(a.x - b.x) < 1e-6 && Math.abs(a.y - b.y) < 1e-6;

// A segment kind, widened to all three: a literal here would type every contour's list as LINE only.
export const kindOf = (k) => (k === 0 ? "LINE" : k === 1 ? "CURVE" : "OFFCURVE");

export function lineInto(n, x, y) {
  n.push({ x: x, y: y, type: kindOf(0) });
}

// Appends the nodes of an elliptic arc about (cx, cy) from angle a0 to a1; h is the handle ratio of a quarter.
export function arcInto(n, cx, cy, rx, ry, a0, a1, h) {
  const pieces = Math.max(1, Math.ceil(Math.abs(a1 - a0) / (Math.PI / 2) - 1e-9));
  const th = (a1 - a0) / pieces;
  const k = (4 / 3) * Math.tan(th / 4) * (h / K90);
  for (let i = 0; i < pieces; i++) {
    const t0 = a0 + i * th;
    const t1 = t0 + th;
    const px0 = cx + rx * Math.cos(t0), py0 = cy + ry * Math.sin(t0);
    const px1 = cx + rx * Math.cos(t1), py1 = cy + ry * Math.sin(t1);
    n.push({ x: px0 - k * rx * Math.sin(t0), y: py0 + k * ry * Math.cos(t0), type: kindOf(2) });
    n.push({ x: px1 + k * rx * Math.sin(t1), y: py1 - k * ry * Math.cos(t1), type: kindOf(2) });
    n.push({ x: px1, y: py1, type: kindOf(1) });
  }
}

// The builder's done(): a last CURVE that lands on the first node closes the contour.
export function closeContour(n) {
  const last = n[n.length - 1] ?? NONE;
  const first = n[0] ?? NONE;
  if (last.type === "CURVE" && near(last, first)) {
    n.pop();
    n[0] = { x: first.x, y: first.y, type: kindOf(1) };
  }
  return n;
}

// path(x, y) with its calls in order: each call is { method: "l" | "arc", args }, then done().
export function pathOf(x, y, calls) {
  const n = [{ x: x, y: y, type: kindOf(0) }];
  for (const c of calls) {
    const a = c.args;
    if (c.method === "l") {
      lineInto(n, a[0] ?? NaN, a[1] ?? NaN);
    } else {
      arcInto(n, a[0] ?? NaN, a[1] ?? NaN, a[2] ?? NaN, a[3] ?? NaN, a[4] ?? NaN, a[5] ?? NaN, a[6] ?? NaN);
    }
  }
  return closeContour(n);
}

const signedArea = (nodes) => {
  let a = 0;
  for (let i = 0; i < nodes.length; i++) {
    const p = nodes[i];
    const q = nodes[(i + 1) % nodes.length] ?? NONE;
    a += p.x * q.y - q.x * p.y;
  }
  return a;
};

// The same polygon, made counter-clockwise whatever order its nodes came in.
function ccw(nodes) {
  const out = [];
  const flip = signedArea(nodes) < 0;
  for (let i = 0; i < nodes.length; i++) {
    const j = flip ? nodes.length - 1 - i : i;
    out.push(nodes[j] ?? NONE);
  }
  return out;
}

// A polygon from four corners, in order, counter-clockwise.
export function quad(x0, y0, x1, y1, x2, y2, x3, y3) {
  const a = { x: x0, y: y0, type: kindOf(0) };
  const b = { x: x1, y: y1, type: kindOf(0) };
  const c = { x: x2, y: y2, type: kindOf(0) };
  const d = { x: x3, y: y3, type: kindOf(0) };
  const out = [];
  if (x0 * y1 - x1 * y0 + x1 * y2 - x2 * y1 + x2 * y3 - x3 * y2 + x3 * y0 - x0 * y3 < 0) {
    out.push(d); out.push(c); out.push(b); out.push(a);
  } else {
    out.push(a); out.push(b); out.push(c); out.push(d);
  }
  return out;
}

// A polygon from points, made counter-clockwise whatever order they came in.
export function poly(pts) {
  const nodes = [];
  for (const p of pts) nodes.push({ x: p[0] ?? NaN, y: p[1] ?? NaN, type: kindOf(0) });
  return ccw(nodes);
}

// An elliptic ring: wide stems at the sides, thin strokes top and bottom. Returns the outline then its counter.
export function ring(F, cx, cy, rx, ry) {
  const irx = Math.max(rx - F.s, 2), iry = Math.max(ry - F.t, 2);
  const outer = [{ x: cx + rx, y: cy, type: kindOf(0) }];
  arcInto(outer, cx, cy, rx, ry, 0, 2 * Math.PI, F.h);
  const inner = [{ x: cx + irx, y: cy, type: kindOf(0) }];
  arcInto(inner, cx, cy, irx, iry, 0, -2 * Math.PI, F.h);
  return [closeContour(outer), closeContour(inner)];
}

// A stroke along an ellipse from angle a0 to a1 (radians); it ends square to the curve.
export function band(F, cx, cy, rx, ry, a0, a1) {
  const irx = Math.max(rx - F.s, 2), iry = Math.max(ry - F.t, 2);
  if (a1 > a0) {
    const n = [{ x: cx + rx * Math.cos(a0), y: cy + ry * Math.sin(a0), type: kindOf(0) }];
    arcInto(n, cx, cy, rx, ry, a0, a1, F.h);
    lineInto(n, cx + irx * Math.cos(a1), cy + iry * Math.sin(a1));
    arcInto(n, cx, cy, irx, iry, a1, a0, F.h);
    return closeContour(n);
  }
  const n = [{ x: cx + irx * Math.cos(a0), y: cy + iry * Math.sin(a0), type: kindOf(0) }];
  arcInto(n, cx, cy, irx, iry, a0, a1, F.h);
  lineInto(n, cx + rx * Math.cos(a1), cy + ry * Math.sin(a1));
  arcInto(n, cx, cy, rx, ry, a1, a0, F.h);
  return closeContour(n);
}

// One contour slid by (dx, dy).
function slideContour(c, dx, dy) {
  const m = [];
  for (const p of c) m.push({ x: p.x + dx, y: p.y + dy, type: p.type });
  return m;
}

// Slides every contour by (dx, dy). dy may be empty, and then means 0.
export function shift(contours, dx, dy) {
  const dyy = dy ?? 0;
  const out = [];
  for (const c of contours) out.push(slideContour(c, dx, dyy));
  return out;
}

// The same, with dy given (what a call inside the library passes).
export function shiftXY(contours, dx, dy) {
  const out = [];
  for (const c of contours) out.push(slideContour(c, dx, dy));
  return out;
}

// The slant: x moves by y * tan(angle), about the baseline.
export function shear(contours, tan) {
  const out = [];
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push({ x: p.x + p.y * tan, y: p.y, type: p.type });
    out.push(m);
  }
  return out;
}

// Turns every contour half way round the point (cx, cy): a 6 becomes a 9.
export function rot180(contours, cx, cy) {
  const out = [];
  for (const c of contours) {
    const m = [];
    for (const p of c) m.push({ x: 2 * cx - p.x, y: 2 * cy - p.y, type: p.type });
    out.push(m);
  }
  return out;
}
