// @ts-nocheck
import { defineRuntime } from "kit/define";
import { grotesk } from "./grotesk.grammar.js";

// Geometry from first principles: a stem is a rectangle, a bowl is a ring of four cubic arcs, an arch is the top of a
// bowl with a leg. `roundness` sets how far the arcs' handles reach (0.58 is a circle's, more is a squircle), and
// `contrast` thins the horizontals against the stem. Segments are [op, ...numbers] in font units, y up.

const handle = (roundness) => 0.4 + 0.3 * roundness;
const round = (n) => Math.round(n * 100) / 100;

function stem(S, H, x, edge) {
  const x0 = edge === "right" ? x - S : x;
  return [["M", x0, 0], ["L", x0 + S, 0], ["L", x0 + S, H], ["L", x0, H], ["Z"]];
}

/** An ellipse from its right end, counterclockwise when `ccw`, clockwise otherwise (a counter runs the other way). */
function ellipse(cx, cy, rx, ry, k, ccw) {
  const q = (sx, sy, ex, ey, c1x, c1y, c2x, c2y) => ["C", c1x, c1y, c2x, c2y, ex, ey];
  const R = [cx + rx, cy], T = [cx, cy + ry], L = [cx - rx, cy], B = [cx, cy - ry];
  if (ccw) {
    return [["M", ...R], q(...R, ...T, cx + rx, cy + k * ry, cx + k * rx, cy + ry), q(...T, ...L, cx - k * rx, cy + ry, cx - rx, cy + k * ry),
      q(...L, ...B, cx - rx, cy - k * ry, cx - k * rx, cy - ry), q(...B, ...R, cx + k * rx, cy - ry, cx + rx, cy - k * ry), ["Z"]];
  }
  return [["M", ...R], q(...R, ...B, cx + rx, cy - k * ry, cx + k * rx, cy - ry), q(...B, ...L, cx - k * rx, cy - ry, cx - rx, cy - k * ry),
    q(...L, ...T, cx - rx, cy + k * ry, cx - k * rx, cy + ry), q(...T, ...R, cx + k * rx, cy + ry, cx + rx, cy + k * ry), ["Z"]];
}

function bowl(S, Thin, k, x, w, H) {
  const rx = w / 2, ry = H / 2, cx = x + rx, cy = ry;
  return [...ellipse(cx, cy, rx, ry, k, true), ...ellipse(cx, cy, rx - S, ry - Thin, k, false)];
}

function arch(S, Thin, k, x, w, H) {
  const mid = H / 2, rx = w / 2, ry = H - mid, cx = x + rx, rxi = rx - S, ryi = ry - Thin;
  return [["M", x, mid], ["C", x, mid + k * ry, cx - k * rx, H, cx, H], ["C", cx + k * rx, H, x + w, mid + k * ry, x + w, mid],
    ["L", x + w, 0], ["L", x + w - S, 0], ["L", x + w - S, mid],
    ["C", x + w - S, mid + k * ryi, cx + k * rxi, H - Thin, cx, H - Thin], ["C", cx - k * rxi, H - Thin, x + S, mid + k * ryi, x + S, mid], ["Z"]];
}

/** Segments as path data, and how many on-curve points they hold. */
const dOf = (segs) => segs.map((s) => s[0] + s.slice(1).map((n) => round(n)).join(" ")).join("");
const nodesOf = (segs) => segs.filter((s) => s[0] !== "Z").length;

export function buildGlyph(face, glyph) {
  const { xHeight, capHeight, stem: S, contrast, roundness } = face;
  const Thin = S * (1 - contrast), k = handle(roundness);
  const height = (h) => (h === "cap" ? capHeight : xHeight);
  let segs = [], right = 0;
  for (const c of glyph.calls) {
    const a = c.args[0];
    if (c.slot === "stem") { segs = segs.concat(stem(S, height(a.height), a.x, a.edge)); right = Math.max(right, a.edge === "right" ? a.x : a.x + S); }
    if (c.slot === "bowl") { segs = segs.concat(bowl(S, Thin, k, a.x, a.width, height(a.height))); right = Math.max(right, a.x + a.width); }
    if (c.slot === "arch") { segs = segs.concat(arch(S, Thin, k, a.x, a.width, xHeight)); right = Math.max(right, a.x + a.width); }
  }
  const advance = (glyph.calls.find((c) => c.slot === "advance")?.args[0]) ?? right + 70;
  return { name: glyph.name, d: dOf(segs), advance, nodes: nodesOf(segs), contours: segs.filter((s) => s[0] === "M").length };
}

const last = (records, was) => (records.length ? records[records.length - 1].value : was);

export const groteskRuntime = defineRuntime(grotesk, {
  clock: () => ({ tick: 1 / 30 }),
  events: { in: { word: 8 } },
  init: (record) => ({
    word: record.word ?? "", stem: record.metrics.stem, stemAt: `arg.${record.name}.metrics:0.stem`,
    roundness: record.metrics.roundness, roundnessAt: `arg.${record.name}.metrics:0.roundness`,
    xHeight: record.metrics.xHeight, capHeight: record.metrics.capHeight,
    glyphs: record.glyph.map((g) => buildGlyph(record.metrics, g)),
  }),
  step: (s, { inputs }) => ({ ...s, word: last(inputs.word, s.word) }),
});
