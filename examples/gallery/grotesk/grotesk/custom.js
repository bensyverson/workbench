// A glyph the Program itself draws: stems, bars, rings and arches placed by name against the face's heights,
// so a custom glyph follows x-height, cap height and the rest exactly as the built-in ones do.
import { vs, hbMid, oval, shoulder } from "./parts.js";

export const HEIGHTS = ["descender", "baseline", "xMid", "xHeight", "capMid", "capHeight", "ascender"];

const heightOf = (F, name) => ({
  descender: F.D, baseline: 0, xMid: F.x / 2, xHeight: F.x, capMid: F.C / 2, capHeight: F.C, ascender: F.A,
})[name];

/** The call's drawing as { ch, c, l, r }: `ch` is the character it draws, "" if the Program gave none. */
export function customGlyph(F, g) {
  const c = [];
  let ch = "";
  for (const call of g.calls) {
    const a = call.args[0];
    if (call.slot === "metrics") ch = String.fromCodePoint(a.code);
    else if (call.slot === "stem") c.push(...vs(F, a.x * F.w, heightOf(F, a.from), heightOf(F, a.to), ""));
    else if (call.slot === "bar") c.push(...hbMid(F, a.x0 * F.w, a.x1 * F.w, heightOf(F, a.at)));
    else if (call.slot === "ring") c.push(...oval(F, a.x0 * F.w, a.x1 * F.w, heightOf(F, a.from), heightOf(F, a.to)));
    else if (call.slot === "arch") c.push(...shoulder(F, a.x0 * F.w, a.x1 * F.w));
  }
  return { ch, c, l: 1, r: 1 };
}
