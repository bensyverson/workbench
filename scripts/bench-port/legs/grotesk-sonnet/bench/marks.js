// The marks and the .notdef (original/digits.js).
import { noContours, node, rect, flatten } from "./prims.js";
import { one, vs, hbMid, dg } from "./parts.js";
import { G } from "./lower.js";

export function square(F) {
  return rect(0, 0, F.s * 1.15, F.s * 1.15);
}

/** MARKS[ch](F) without its advance (markAdvance has it). */
export function mark(F, ch) {
  if (ch === ".") return G(one(square(F)), 1.2, 1.2);
  if (ch === ",") return G([...one(square(F)), ...dg(F, F.s * 0.5, 0, F.s * 0.05, -F.s * 1.3, 1)], 1.2, 1.2);
  if (ch === "-") return G(hbMid(F, 0, 260 * F.w, F.x * 0.46), 1, 1);
  if (ch === ":") return G([...one(square(F)), ...one(rect(0, F.x - F.s * 1.15, F.s * 1.15, F.x))], 1.2, 1.2);
  if (ch === "!") return G([...vs(F, 0, F.C * 0.3, F.C, false, false), ...one(rect(0, 0, F.s, F.s))], 1.2, 1.2);
  if (ch === "'") return G(vs(F, 0, F.C * 0.62, F.C, false, false), 1.2, 1.2);
  return G(noContours(), 1, 1);
}

/** Only the space has an advance of its own. */
export function markAdvance(F, ch) {
  return ch === " " ? 230 * F.w : null;
}

export function marksFlat(F, ch) {
  const rec = mark(F, ch);
  const f = flatten(rec.c);
  return { nodes: f.nodes, ends: f.ends, l: rec.l, r: rec.r, adv: markAdvance(F, ch) };
}

/** The box a missing character is drawn as: an outline with a counter, cap-height tall. */
export function notdef(F) {
  const w = 480 * F.w, e = Math.min(F.s, 50);
  const hole = [];
  hole.push(node(e, e, 0));
  hole.push(node(e, F.C - e, 0));
  hole.push(node(w - e, F.C - e, 0));
  hole.push(node(w - e, e, 0));
  const c = one(rect(0, 0, w, F.C));
  c.push(hole);
  return G(c, 1, 1);
}

export function notdefFlat(F) {
  const rec = notdef(F);
  const f = flatten(rec.c);
  return { nodes: f.nodes, ends: f.ends, l: rec.l, r: rec.r };
}
