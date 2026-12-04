// @ts-nocheck: Bench, read by the kit from this text
// The reference's face build. Never given to a leg. The Map of made glyphs is a list searched by character.
import { bounds, shear, shift, pathData } from "./prims.js";
import { lower } from "./lower.js";
import { mark, notdef } from "./marks.js";
import { customGlyph } from "./custom.js";

export function nameOf(ch) {
  if (ch === " ") return "space";
  if (ch === ".") return "period";
  if (ch === ",") return "comma";
  if (ch === "-") return "hyphen";
  if (ch === ":") return "colon";
  if (ch === "!") return "exclam";
  if (ch === "'") return "quotesingle";
  if (ch === "0") return "zero";
  if (ch === "1") return "one";
  if (ch === "2") return "two";
  if (ch === "3") return "three";
  if (ch === "4") return "four";
  if (ch === "5") return "five";
  if (ch === "6") return "six";
  if (ch === "7") return "seven";
  if (ch === "8") return "eight";
  if (ch === "9") return "nine";
  return ch;
}

// CHARSET with the capitals and digits empty: the space, the lowercase, the marks.
const CHARSET = [" ", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", ".", ",", "-", ":", "!", "'"];

const isMark = (ch) => ch === " " || ch === "." || ch === "," || ch === "-" || ch === ":" || ch === "!" || ch === "'";

function count(c) {
  let n = 0;
  for (const k of c) n = n + k.length;
  return n;
}

// `empty` is the advance of a glyph with nothing drawn.
function shape(F, ch, name, c0, l, r, empty, custom) {
  const c = F.tan !== 0 ? shear(c0, F.tan) : c0;
  if (c.length === 0) {
    return { ch, name, custom, adv: empty, lsb: 0, rsb: 0, x0: 0, x1: 0, y0: 0, y1: 0, contours: 0, nodes: 0, d: "" };
  }
  const b = bounds(c);
  const lsb = F.sb * l;
  const rsb = F.sb * r;
  const placed = shift(c, lsb - b.x0, 0);
  return {
    ch, name, custom, adv: b.x1 - b.x0 + lsb + rsb, lsb, rsb,
    x0: lsb, x1: lsb + (b.x1 - b.x0), y0: b.y0, y1: b.y1,
    contours: placed.length, nodes: count(placed), d: pathData(placed),
  };
}

function covered(F, ch) {
  const g = isMark(ch) ? mark(F, ch) : lower(F, ch);
  return shape(F, ch, nameOf(ch), g.c, g.l, g.r, 230 * F.w, false);
}

export function buildFace(F, customs) {
  const none = notdef(F);
  const made = [shape(F, "", ".notdef", none.c, none.l, none.r, 230 * F.w, false)];
  for (const ch of CHARSET) made.push(covered(F, ch));
  for (const g of customs) {
    const rec = customGlyph(F, g);
    if (rec.ch === "") continue;
    const one = shape(F, rec.ch, g.glyph, rec.c, rec.l, rec.r, 230 * F.w, true);
    let place = -1;
    for (let i = 1; i < made.length; i++) {
      const had = made[i];
      if (had != null && had.ch === rec.ch) place = i;
    }
    if (place < 0) made.push(one);
    else made[place] = one;
  }
  return made;
}
