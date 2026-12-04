// The few marks the face covers, and the .notdef. (The digits are not part of this port: DIGITS is empty.)
import { G, rect, vs, hbMid, dg } from "./parts.js";
import { kindOf } from "./prims.js";

// MARKS[ch](F) for the space and the six marks. Only the space has an adv.
// The space has no contours: a list made with one item and emptied, so it has its type.
function noContours() {
  const none = [rect(0, 0, 0, 0)];
  none.pop();
  return none;
}

// The one record every mark is: adv is null for every mark but the space (an absent field and null are the same).
function markRec(c, l, r, isSpace, adv) {
  return { c: c, l: l, r: r, adv: isSpace ? adv : null };
}

// MARKS[ch](F) for the space and the six marks.
export function markOf(F, ch) {
  if (ch === " ") return markRec(noContours(), 1, 1, true, 230 * F.w);
  if (ch === ".") return markRec([rect(0, 0, F.s * 1.15, F.s * 1.15)], 1.2, 1.2, false, 0);
  if (ch === ",") return markRec([rect(0, 0, F.s * 1.15, F.s * 1.15), ...dg(F, F.s * 0.5, 0, F.s * 0.05, -F.s * 1.3, 1)], 1.2, 1.2, false, 0);
  if (ch === "-") return markRec(hbMid(F, 0, 260 * F.w, F.x * 0.46), 1, 1, false, 0);
  if (ch === ":") return markRec([rect(0, 0, F.s * 1.15, F.s * 1.15), rect(0, F.x - F.s * 1.15, F.s * 1.15, F.x)], 1.2, 1.2, false, 0);
  if (ch === "!") return markRec([...vs(F, 0, F.C * 0.3, F.C, false, false), rect(0, 0, F.s, F.s)], 1.2, 1.2, false, 0);
  return markRec(vs(F, 0, F.C * 0.62, F.C, false, false), 1.2, 1.2, false, 0);
}

// The box a missing character is drawn as: an outline with a counter, cap-height tall.
export function notdef(F) {
  const w = 480 * F.w, e = Math.min(F.s, 50);
  const hole = [];
  hole.push({ x: e, y: e, type: kindOf(0) });
  hole.push({ x: e, y: F.C - e, type: kindOf(0) });
  hole.push({ x: w - e, y: F.C - e, type: kindOf(0) });
  hole.push({ x: w - e, y: e, type: kindOf(0) });
  return G([rect(0, 0, w, F.C), hole], 1, 1);
}
