import { defineRuntime } from "kit/define";
import { typeface } from "./grotesk.grammar.js";

// Outlines are computed here from the Program's calls and params. Nothing is typed in as path data.
const K = 0.5523;          // cubic handle length for a quarter ellipse
const ARCH_SHOULDER = 0.6; // where an arch's shoulder sits, as a share of its reach
const RAIL_X = -60;        // where the xHeight handle sits, left of the glyphs
const DEFAULT_WORD = "Hon";

// A path is { start, ops }: ops are { type: "L", x, y } or { type: "C", c1, c2, x, y }, and the last op ends at start.
function pathBuilder(sx, sy) {
  const path = { start: { x: sx, y: sy }, ops: [] };
  let at = { x: sx, y: sy };
  const add = (x, y) => {
    if (x === at.x && y === at.y) return;
    path.ops.push({ type: "L", x, y });
    at = { x, y };
  };
  const curve = (c1x, c1y, c2x, c2y, x, y) => {
    path.ops.push({ type: "C", c1: { x: c1x, y: c1y }, c2: { x: c2x, y: c2y }, x, y });
    at = { x, y };
  };
  return { path, add, curve };
}

// A rounded rectangle, counter-clockwise from the bottom edge's left end. rho is the corner radius as a share of half the size.
function roundRect(l, b, r, t, rho) {
  const w = r - l, h = t - b;
  const rx = Math.max(0, Math.min(rho * w / 2, w / 2));
  const ry = Math.max(0, Math.min(rho * h / 2, h / 2));
  const round = rx > 0 && ry > 0;
  const p = pathBuilder(l + rx, b);
  p.add(r - rx, b);
  if (round) p.curve(r - rx + K * rx, b, r, b + ry - K * ry, r, b + ry); else p.add(r, b + ry);
  p.add(r, t - ry);
  if (round) p.curve(r, t - ry + K * ry, r - rx + K * rx, t, r - rx, t); else p.add(r - rx, t);
  p.add(l + rx, t);
  if (round) p.curve(l + rx - K * rx, t, l, t - ry + K * ry, l, t - ry); else p.add(l, t - ry);
  p.add(l, b + ry);
  if (round) p.curve(l, b + ry - K * ry, l + rx - K * rx, b, l + rx, b); else p.add(l + rx, b);
  return p.path;
}

// The same path run the other way round, so a counter winds against its outline.
function reversed(path) {
  const pts = [path.start, ...path.ops.map((op) => ({ x: op.x, y: op.y }))];
  const ops = [];
  for (let i = path.ops.length - 1; i >= 0; i--) {
    const op = path.ops[i];
    const to = pts[i];
    ops.push(op.type === "L" ? { type: "L", x: to.x, y: to.y } : { type: "C", c1: op.c2, c2: op.c1, x: to.x, y: to.y });
  }
  return { start: path.start, ops };
}

// An arch: two legs and a shoulder, from the baseline up and over to the right leg.
function archPath(l, r, reach, W) {
  const cx = (l + r) / 2, rx = (r - l) / 2;
  const yc = reach * ARCH_SHOULDER, ry = reach - yc;
  const rxi = rx - W, ryi = ry - W;
  return {
    start: { x: l, y: 0 },
    ops: [
      { type: "L", x: l, y: yc },
      { type: "C", c1: { x: l, y: yc + K * ry }, c2: { x: cx - K * rx, y: reach }, x: cx, y: reach },
      { type: "C", c1: { x: cx + K * rx, y: reach }, c2: { x: r, y: yc + K * ry }, x: r, y: yc },
      { type: "L", x: r, y: 0 },
      { type: "L", x: r - W, y: 0 },
      { type: "L", x: r - W, y: yc },
      { type: "C", c1: { x: r - W, y: yc + K * ryi }, c2: { x: cx + K * rxi, y: reach - W }, x: cx, y: reach - W },
      { type: "C", c1: { x: cx - K * rxi, y: reach - W }, c2: { x: l + W, y: yc + K * ryi }, x: l + W, y: yc },
      { type: "L", x: l + W, y: 0 },
      { type: "L", x: l, y: 0 },
    ],
  };
}

// A closed path to nodes: the start node takes the type of the segment that ends on it, and that
// segment's end is not repeated.
function nodesOf(path, contour) {
  const out = [];
  const last = path.ops[path.ops.length - 1];
  out.push({ x: path.start.x, y: path.start.y, kind: last.type === "C" ? "CURVE" : "LINE", contour });
  path.ops.forEach((op, i) => {
    if (i === path.ops.length - 1) {
      if (op.type === "C") {
        out.push({ x: op.c1.x, y: op.c1.y, kind: "OFFCURVE", contour });
        out.push({ x: op.c2.x, y: op.c2.y, kind: "OFFCURVE", contour });
      }
      return;
    }
    if (op.type === "L") out.push({ x: op.x, y: op.y, kind: "LINE", contour });
    else {
      out.push({ x: op.c1.x, y: op.c1.y, kind: "OFFCURVE", contour });
      out.push({ x: op.c2.x, y: op.c2.y, kind: "OFFCURVE", contour });
      out.push({ x: op.x, y: op.y, kind: "CURVE", contour });
    }
  });
  return out;
}

function pv(record, name) {
  return record.proportions[name];
}

// Builds the whole state from the Program and the word. Nothing is kept between steps.
function build(record, word) {
  const W = pv(record, "stemWidth");
  const xHeight = pv(record, "xHeight");
  const capHeight = pv(record, "capHeight");
  const rho = pv(record, "roundness");
  const reachOf = (r) => (r === "xHeight" ? xHeight : capHeight);

  const glyphs = [];
  let guideX = null;
  for (const g of record.glyph) {
    const contours = [];
    let advance = 0, unicode = 0;
    for (const call of g.calls) {
      const a = call.args[0];
      if (call.slot === "metrics") { advance = a.advance; unicode = a.unicode; continue; }
      if (call.slot === "stem") {
        const x0 = a.from === "left" ? a.inset : advance - a.inset - W;
        if (a.from === "left" && guideX === null) guideX = x0;
        contours.push(roundRect(x0, 0, x0 + W, reachOf(a.reach), 0));
      } else if (call.slot === "bar") {
        contours.push(roundRect(a.left, a.y - a.thickness / 2, a.right, a.y + a.thickness / 2, 0));
      } else if (call.slot === "ring") {
        const top = reachOf(a.reach) + a.overshoot, bottom = -a.overshoot;
        contours.push(roundRect(a.left, bottom, a.right, top, rho));
        contours.push(reversed(roundRect(a.left + W, bottom + W, a.right - W, top - W, rho)));
      } else if (call.slot === "arch") {
        contours.push(archPath(a.left, a.right, reachOf(a.reach), W));
      }
    }
    // A ring's counter is its own contour; every contour is closed.
    const nodes = [];
    contours.forEach((p, i) => nodes.push(...nodesOf(p, i)));
    glyphs.push({
      name: g.glyph,
      unicode,
      advance,
      count: nodes.length,
      contours: contours.length,
      nodes,
    });
  }

  // The word sets its glyphs one after another at each one's advance.
  const line = [];
  let dx = 0;
  for (const ch of word) {
    const index = glyphs.findIndex((g) => g.name === ch);
    if (index < 0) continue;
    line.push({ glyph: index, dx });
    dx += glyphs[index].advance;
  }

  return {
    word,
    stemWidth: W,
    xHeight,
    capHeight,
    guideX: guideX ?? 0,
    railX: RAIL_X,
    line,
    glyphs,
  };
}

export const typefaceRuntime = defineRuntime(typeface, {
  clock: (record) => ({ demand: true }),
  init: (record) => build(record, DEFAULT_WORD),
  step(state, { record, inputs }) {
    const records = inputs.word;
    const word = records.length > 0 ? records[records.length - 1].value : state.word;
    return build(record, word);
  },
  events: { in: { word: 8 }, out: {} },
});
