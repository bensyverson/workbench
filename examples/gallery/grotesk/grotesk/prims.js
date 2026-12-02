// Outline primitives. A contour is a closed list of nodes { x, y, type }, y up, as a .glyphs file lists them: a node's
// type is that of the segment that ends on it (LINE, or CURVE preceded by two OFFCURVE). The first node's type is the
// segment that closes the contour. Every solid contour runs counter-clockwise and every counter clockwise-reversed, so
// overlapping solids add under the nonzero rule instead of cancelling.
const K90 = 0.5523;

const near = (a, b) => Math.abs(a.x - b.x) < 1e-6 && Math.abs(a.y - b.y) < 1e-6;

/** A contour under construction, starting on-curve at (x, y). */
export function path(x, y) {
  const n = [{ x, y, type: "LINE" }];
  const p = {
    l(px, py) {
      n.push({ x: px, y: py, type: "LINE" });
      return p;
    },
    /** An elliptic arc about (cx, cy) from angle a0 to a1 (radians, either way round); h is the handle ratio of a quarter (0.5523 is a circle). */
    arc(cx, cy, rx, ry, a0, a1, h) {
      const pieces = Math.max(1, Math.ceil(Math.abs(a1 - a0) / (Math.PI / 2) - 1e-9));
      const th = (a1 - a0) / pieces;
      const k = (4 / 3) * Math.tan(th / 4) * (h / K90);
      for (let i = 0; i < pieces; i++) {
        const t0 = a0 + i * th;
        const t1 = t0 + th;
        const px0 = cx + rx * Math.cos(t0), py0 = cy + ry * Math.sin(t0);
        const px1 = cx + rx * Math.cos(t1), py1 = cy + ry * Math.sin(t1);
        n.push({ x: px0 - k * rx * Math.sin(t0), y: py0 + k * ry * Math.cos(t0), type: "OFFCURVE" });
        n.push({ x: px1 + k * rx * Math.sin(t1), y: py1 - k * ry * Math.cos(t1), type: "OFFCURVE" });
        n.push({ x: px1, y: py1, type: "CURVE" });
      }
      return p;
    },
    done() {
      const last = n[n.length - 1];
      if (last.type === "CURVE" && near(last, n[0])) {
        n.pop();
        n[0].type = "CURVE";
      }
      return n;
    },
  };
  return p;
}

const signedArea = (nodes) => {
  let a = 0;
  nodes.forEach((p, i) => {
    const q = nodes[(i + 1) % nodes.length];
    a += p.x * q.y - q.x * p.y;
  });
  return a;
};

/** A polygon from points, made counter-clockwise whatever order they came in. */
export function poly(pts) {
  const nodes = pts.map(([x, y]) => ({ x, y, type: "LINE" }));
  return signedArea(nodes) < 0 ? nodes.reverse() : nodes;
}

export const rect = (x0, y0, x1, y1) => poly([[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);

/** A stroke between two centre points, with flat horizontal ends of width wd. */
export const diag = (xa, ya, xb, yb, wd) => poly([[xa - wd / 2, ya], [xa + wd / 2, ya], [xb + wd / 2, yb], [xb - wd / 2, yb]]);

/** An elliptic ring: wide stems at the sides, thin strokes top and bottom. Returns the outline then its counter. */
export function ring(F, cx, cy, rx, ry) {
  const irx = Math.max(rx - F.s, 2), iry = Math.max(ry - F.t, 2);
  return [
    path(cx + rx, cy).arc(cx, cy, rx, ry, 0, 2 * Math.PI, F.h).done(),
    path(cx + irx, cy).arc(cx, cy, irx, iry, 0, -2 * Math.PI, F.h).done(),
  ];
}

/** A stroke along an ellipse from angle a0 to a1 (radians); it ends square to the curve. */
export function band(F, cx, cy, rx, ry, a0, a1) {
  const irx = Math.max(rx - F.s, 2), iry = Math.max(ry - F.t, 2);
  const at = (r, q, a) => [cx + r * Math.cos(a), cy + q * Math.sin(a)];
  if (a1 > a0) {
    const [ox, oy] = at(rx, ry, a0);
    const [ix, iy] = at(irx, iry, a1);
    return path(ox, oy).arc(cx, cy, rx, ry, a0, a1, F.h).l(ix, iy).arc(cx, cy, irx, iry, a1, a0, F.h).done();
  }
  const [ix, iy] = at(irx, iry, a0);
  const [ox, oy] = at(rx, ry, a1);
  return path(ix, iy).arc(cx, cy, irx, iry, a0, a1, F.h).l(ox, oy).arc(cx, cy, rx, ry, a1, a0, F.h).done();
}

const map = (contours, f) => contours.map((c) => c.map((p) => ({ ...p, ...f(p) })));

/** Slides every contour by (dx, dy). */
export const shift = (contours, dx, dy = 0) => map(contours, (p) => ({ x: p.x + dx, y: p.y + dy }));
/** The slant: x moves by y * tan(angle), about the baseline. */
export const shear = (contours, tan) => map(contours, (p) => ({ x: p.x + p.y * tan }));
/** Turns every contour half way round the point (cx, cy): a 6 becomes a 9. */
export const rot180 = (contours, cx, cy) => map(contours, (p) => ({ x: 2 * cx - p.x, y: 2 * cy - p.y }));

/** The box of the drawn outline, curves sampled (control points alone would overstate it). */
export function bounds(contours) {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  const see = (x, y) => {
    x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y);
  };
  for (const c of contours) {
    c.forEach((p, i) => {
      if (p.type === "OFFCURVE") return;
      see(p.x, p.y);
      if (p.type !== "CURVE") return;
      const a = c[(i - 3 + c.length) % c.length], b = c[(i - 2 + c.length) % c.length], d = c[(i - 1 + c.length) % c.length];
      for (let k = 1; k < 8; k++) {
        const u = k / 8, v = 1 - u;
        see(v ** 3 * a.x + 3 * v * v * u * b.x + 3 * v * u * u * d.x + u ** 3 * p.x, v ** 3 * a.y + 3 * v * v * u * b.y + 3 * v * u * u * d.y + u ** 3 * p.y);
      }
    });
  }
  return x0 === Infinity ? { x0: 0, y0: 0, x1: 0, y1: 0 } : { x0, y0, x1, y1 };
}

const r1 = (v) => Math.round(v * 10) / 10;

/** SVG path data (y up, the glyph's own units) for a list of contours. */
export function pathData(contours) {
  let d = "";
  for (const c of contours) {
    const n = c.length;
    d += `M${r1(c[0].x)} ${r1(c[0].y)}`;
    let off = [];
    for (let i = 1; i < n; i++) {
      const p = c[i];
      if (p.type === "OFFCURVE") off.push(p);
      else if (p.type === "CURVE") {
        d += `C${r1(off[0].x)} ${r1(off[0].y)} ${r1(off[1].x)} ${r1(off[1].y)} ${r1(p.x)} ${r1(p.y)}`;
        off = [];
      } else d += `L${r1(p.x)} ${r1(p.y)}`;
    }
    if (c[0].type === "CURVE") d += `C${r1(off[0].x)} ${r1(off[0].y)} ${r1(off[1].x)} ${r1(off[1].y)} ${r1(c[0].x)} ${r1(c[0].y)}`;
    d += "Z";
  }
  return d;
}

/** Contours back from path data (the export reads what the state holds). */
export function fromPathData(d) {
  const out = [];
  let cur = null;
  const re = /([MLCZ])([^MLCZ]*)/g;
  for (const m of d.matchAll(re)) {
    const v = m[2].trim() === "" ? [] : m[2].trim().split(/\s+/).map(Number);
    if (m[1] === "M") {
      cur = [{ x: v[0], y: v[1], type: "LINE" }];
    } else if (m[1] === "L") cur.push({ x: v[0], y: v[1], type: "LINE" });
    else if (m[1] === "C") {
      cur.push({ x: v[0], y: v[1], type: "OFFCURVE" }, { x: v[2], y: v[3], type: "OFFCURVE" }, { x: v[4], y: v[5], type: "CURVE" });
    } else {
      const first = cur[0];
      const last = cur[cur.length - 1];
      if (last.type === "CURVE" && near(last, first)) {
        cur.pop();
        first.type = "CURVE";
      }
      out.push(cur);
    }
  }
  return out;
}
