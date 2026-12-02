// Outlines from first principles. A path is { start: [x, y], segs: [...] }, each seg
// { c1, c2, to } (a cubic) or { to } (a straight line); the last seg returns to start.
const r2 = (v) => Math.round(v * 100) / 100;
const pt = (p) => [r2(p[0]), r2(p[1])];

export function faceOf(record) {
  return {
    stem: record.stemWidth, contrast: record.contrast, roundness: record.roundness,
    xHeight: record.xHeight, capHeight: record.capHeight, ascender: record.ascender, descender: record.descender,
  };
}

// roundness 0..1 -> the cubic handle length as a fraction of the radius: 0.5523 is a circle, larger is a squircle
export const kOf = (roundness) => 0.2 + 0.65 * roundness;

function rect(x0, y0, x1, y1) {
  // counter-clockwise in y-up coordinates
  return { start: pt([x0, y0]), segs: [{ to: pt([x1, y0]) }, { to: pt([x1, y1]) }, { to: pt([x0, y1]) }, { to: pt([x0, y0]) }] };
}

// four cubic quarters round an ellipse; dir 1 = counter-clockwise, -1 = clockwise; starts at the right-hand point
function ring(cx, cy, rx, ry, k, dir) {
  const P = (a) => [cx + rx * Math.round(Math.cos(a)), cy + ry * Math.round(Math.sin(a))];
  const T = (a) => [-rx * Math.round(Math.sin(a)) * dir, ry * Math.round(Math.cos(a)) * dir];
  const segs = [];
  for (let i = 0; i < 4; i++) {
    const a0 = (i * dir * Math.PI) / 2, a1 = ((i + 1) * dir * Math.PI) / 2;
    const p0 = P(a0), p1 = P(a1), t0 = T(a0), t1 = T(a1);
    segs.push({ c1: pt([p0[0] + k * t0[0], p0[1] + k * t0[1]]), c2: pt([p1[0] - k * t1[0], p1[1] - k * t1[1]]), to: pt(p1) });
  }
  return { start: pt(P(0)), segs };
}

function bowl(f, left, right, bottom, top) {
  const k = kOf(f.roundness), t = f.stem * (1 - f.contrast);
  const cx = (left + right) / 2, cy = (bottom + top) / 2;
  const rx = (right - left) / 2, ry = (top - bottom) / 2;
  const irx = Math.max(rx - f.stem, 4), iry = Math.max(ry - t, 4);
  return [ring(cx, cy, rx, ry, k, 1), ring(cx, cy, irx, iry, k, -1)];
}

// a shoulder: starts on a stem at its left edge, rises from `spring`, rounds over the top, comes down a leg to the baseline
function arch(f, left, right, top, spring) {
  const k = kOf(f.roundness), s = f.stem, t = s * (1 - f.contrast);
  const xm = (left + s + right) / 2, il = left + s, ir = right - s;
  const ox = xm - left, oy = top - spring;
  const ix = xm - il, iy = top - t - spring;
  const bottom = 0;
  return [{
    start: pt([left, spring]),
    segs: [
      { c1: pt([left, spring + k * oy]), c2: pt([xm - k * ox, top]), to: pt([xm, top]) },
      { c1: pt([xm + k * (right - xm), top]), c2: pt([right, spring + k * oy]), to: pt([right, spring]) },
      { to: pt([right, bottom]) },
      { to: pt([ir, bottom]) },
      { to: pt([ir, spring]) },
      { c1: pt([ir, spring + k * iy]), c2: pt([xm + k * (ir - xm), top - t]), to: pt([xm, top - t]) },
      { c1: pt([xm - k * ix, top - t]), c2: pt([il, spring + k * iy]), to: pt([il, spring]) },
      { to: pt([left, spring]) },
    ],
  }];
}

export function buildGlyph(f, g) {
  const t = f.stem * (1 - f.contrast);
  let advance = 500;
  const paths = [];
  for (const c of g.calls) {
    const a = c.args;
    if (c.slot === "advance") advance = a[0];
    else if (c.slot === "stem") paths.push(rect(a[0], a[1], a[0] + f.stem, a[2]));
    else if (c.slot === "barUp") paths.push(rect(a[0], a[2], a[1], a[2] + t));
    else if (c.slot === "barDown") paths.push(rect(a[0], a[2] - t, a[1], a[2]));
    else if (c.slot === "bowl") paths.push(...bowl(f, a[0], a[1], a[2], a[3]));
    else if (c.slot === "arch") paths.push(...arch(f, a[0], a[1], a[2], a[3]));
  }
  return { name: g.name, advance, paths };
}

// the nodes of a closed path, as a .glyphs file lists them: a curve is two off-curve points then a curve point
export function nodesOf(path) {
  const n = path.segs.length, out = [];
  const last = path.segs[n - 1];
  out.push({ x: path.start[0], y: path.start[1], type: last.c1 ? "CURVE" : "LINE" });
  for (let i = 0; i < n - 1; i++) {
    const s = path.segs[i];
    if (s.c1) { out.push({ x: s.c1[0], y: s.c1[1], type: "OFFCURVE" }, { x: s.c2[0], y: s.c2[1], type: "OFFCURVE" }); }
    out.push({ x: s.to[0], y: s.to[1], type: s.c1 ? "CURVE" : "LINE" });
  }
  if (last.c1) out.push({ x: last.c1[0], y: last.c1[1], type: "OFFCURVE" }, { x: last.c2[0], y: last.c2[1], type: "OFFCURVE" });
  return out;
}

// SVG path data, moved right by dx, with y negated (the page's frame runs down)
export function pathD(path, dx) {
  const q = (p) => r2(p[0] + dx) + " " + r2(-p[1]);
  let d = "M" + q(path.start);
  for (const s of path.segs) d += s.c1 ? "C" + q(s.c1) + " " + q(s.c2) + " " + q(s.to) : "L" + q(s.to);
  return d + "Z";
}

export function glyphD(glyph, dx) {
  return glyph.paths.map((p) => pathD(p, dx)).join("");
}

export function metricsOf(glyph) {
  let nodes = 0, curves = 0, lines = 0, left = Infinity, right = -Infinity;
  for (const p of glyph.paths) {
    nodes += nodesOf(p).length;
    for (const s of p.segs) {
      if (s.c1) curves++; else lines++;
      for (const q of s.c1 ? [s.c1, s.c2, s.to] : [s.to]) { left = Math.min(left, q[0]); right = Math.max(right, q[0]); }
    }
  }
  return { name: glyph.name, advance: glyph.advance, paths: glyph.paths.length, nodes, curves, lines, left: left === Infinity ? 0 : left, right: right === -Infinity ? 0 : right };
}

export function buildAll(record) {
  const f = faceOf(record);
  return { face: f, glyphs: record.glyph.map((g) => buildGlyph(f, g)) };
}
