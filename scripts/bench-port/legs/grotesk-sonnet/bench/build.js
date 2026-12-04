// The whole face from F (original/build.js), with the capitals and digits left out.
import { boundsOf, slant, slide } from "./prims.js";
import { writePath } from "./pathdata.js";
import { lower, G } from "./lower.js";
import { mark, markAdvance, notdef } from "./marks.js";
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

export const LOWERCASE = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z"];
export const PUNCTUATION = [".", ",", "-", ":", "!", "'"];

/** One recipe made into a glyph: slanted, then moved so its side bearings are the face's. adv is the advance of an empty one. */
export function shape(F, ch, name, rec, adv, custom) {
  let c = rec.c;
  if (F.tan !== 0) c = slant(c, F.tan);
  let advance = 0;
  let lsb = 0, rsb = 0, b = { x0: 0, y0: 0, x1: 0, y1: 0 };
  if (c.length === 0) advance = adv ?? 230 * F.w;
  else {
    b = boundsOf(c);
    lsb = F.sb * rec.l;
    rsb = F.sb * rec.r;
    c = slide(c, lsb - b.x0, 0);
    advance = b.x1 - b.x0 + lsb + rsb;
  }
  let nodes = 0;
  for (const k of c) nodes += k.length;
  return {
    ch, name, custom, adv: advance, lsb, rsb,
    x0: lsb, x1: lsb + (b.x1 - b.x0), y0: b.y0, y1: b.y1,
    contours: c.length, nodes, d: writePath(c),
  };
}

/** Sets a glyph under its character: a character already made keeps its place. */
export function put(made, glyph) {
  for (let i = 0; i < made.length; i++) {
    const old = made[i];
    if (old.ch === glyph.ch) {
      made[i] = glyph;
      return;
    }
  }
  made.push(glyph);
}

export function buildFace(F, customs) {
  const made = [shape(F, " ", nameOf(" "), mark(F, " "), markAdvance(F, " "), false)];
  for (const ch of LOWERCASE) put(made, shape(F, ch, nameOf(ch), lower(F, ch), null, false));
  for (const ch of PUNCTUATION) put(made, shape(F, ch, nameOf(ch), mark(F, ch), markAdvance(F, ch), false));
  for (const g of customs) {
    const rec = customGlyph(F, g);
    if (rec.ch !== "") put(made, shape(F, rec.ch, g.glyph, G(rec.c, rec.l, rec.r), null, true));
  }
  const out = [shape(F, "", ".notdef", notdef(F), null, false)];
  for (const m of made) out.push(m);
  return out;
}
