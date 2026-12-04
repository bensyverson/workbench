// @ts-nocheck: Bench, read by the kit from this text
// The reference's marks and .notdef. Never given to a leg.
import { rect, node, flatten, one, two, join } from "./prims.js";
import { vs, hbMid, dg } from "./parts.js";
import { glyph } from "./lower.js";

const square = (F) => rect(0, 0, F.s * 1.15, F.s * 1.15);

function drawnMark(F, ch) {
  if (ch === ".") return glyph(one(square(F)), 1.2, 1.2);
  if (ch === ",") return glyph(join(one(square(F)), dg(F, F.s * 0.5, 0, F.s * 0.05, -F.s * 1.3, 1)), 1.2, 1.2);
  if (ch === "-") return glyph(hbMid(F, 0, 260 * F.w, F.x * 0.46), 1, 1);
  if (ch === ":") return glyph(two(square(F), rect(0, F.x - F.s * 1.15, F.s * 1.15, F.x)), 1.2, 1.2);
  if (ch === "!") return glyph(join(vs(F, 0, F.C * 0.3, F.C, ""), one(rect(0, 0, F.s, F.s))), 1.2, 1.2);
  return glyph(vs(F, 0, F.C * 0.62, F.C, ""), 1.2, 1.2);
}

// The space draws nothing. A bare [] has no item type, so it is a list emptied again.
function nothing(F) {
  const out = one(square(F));
  out.pop();
  return out;
}

export function mark(F, ch) {
  if (ch === " ") return glyph(nothing(F), 1, 1);
  return drawnMark(F, ch);
}

// The space is the one recipe with an advance; it is empty for the others.
export function markFlat(F, ch) {
  const g = mark(F, ch);
  const f = flatten(g.c);
  const adv = ch === " " ? 230 * F.w : null;
  return { nodes: f.nodes, ends: f.ends, l: g.l, r: g.r, adv };
}

// The counter's nodes as a growable list, like every other contour.
function counted(nodes) {
  const out = [];
  for (const p of nodes) out.push(p);
  return out;
}

export function notdef(F) {
  const w = 480 * F.w;
  const e = Math.min(F.s, 50);
  const hole = [node(e, e, "LINE"), node(e, F.C - e, "LINE"), node(w - e, F.C - e, "LINE"), node(w - e, e, "LINE")];
  return glyph(two(rect(0, 0, w, F.C), counted(hole)), 1, 1);
}

export function notdefFlat(F) {
  const g = notdef(F);
  const f = flatten(g.c);
  return { nodes: f.nodes, ends: f.ends, l: g.l, r: g.r };
}
