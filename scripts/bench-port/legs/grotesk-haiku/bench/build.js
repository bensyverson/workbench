// The whole face from F: .notdef, the space, the lowercase, the marks, then the characters only the customs draw.
import { lowerOf } from "./lower.js";
import { markOf, notdef } from "./digits.js";
import { customGlyph } from "./custom.js";
import { bounds } from "./bounds.js";
import { shear, shiftXY } from "./prims.js";
import { pathData } from "./pathdata.js";
import { nameOf } from "./names.js";

// The order a font lists them in: the space, the lowercase, then the marks (UPPER and DIGITS are empty here).
const CHARSET = [
  " ", "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z",
  ".", ",", "-", ":", "!", "'",
];

function recipeOf(F, ch) {
  if (ch === " " || ch === "." || ch === "," || ch === "-" || ch === ":" || ch === "!" || ch === "'") return markOf(F, ch);
  return lowerOf(F, ch);
}

// One recipe made into a glyph: slanted, then moved so its side bearings are the face's.
function shapeOf(F, ch, name, rec, custom) {
  let c = rec.c;
  if (F.tan !== 0) c = shear(c, F.tan);
  let adv = 0;
  let lsb = 0, rsb = 0;
  let b = { x0: 0, y0: 0, x1: 0, y1: 0 };
  if (c.length === 0) adv = rec.adv ?? 230 * F.w;
  else {
    b = bounds(c);
    lsb = F.sb * rec.l;
    rsb = F.sb * rec.r;
    c = shiftXY(c, lsb - b.x0, 0);
    adv = b.x1 - b.x0 + lsb + rsb;
  }
  let nodes = 0;
  for (let i = 0; i < c.length; i++) nodes += c[i].length;
  return {
    ch: ch, name: name, custom: custom, adv: adv, lsb: lsb, rsb: rsb,
    x0: lsb, x1: lsb + (b.x1 - b.x0), y0: b.y0, y1: b.y1,
    contours: c.length, nodes: nodes, d: pathData(c),
  };
}

// Every glyph of the face, .notdef first. A custom glyph replaces a covered character in its place, or is added last.
export function buildFace(F, customs) {
  const table = [];
  for (const ch of CHARSET) table.push(shapeOf(F, ch, nameOf(ch), recipeOf(F, ch), false));
  for (const g of customs) {
    const rec = customGlyph(F, g);
    if (rec.ch !== "") {
      const made = shapeOf(F, rec.ch, g.glyph, rec, true);
      let k = -1;
      for (let i = 0; i < table.length; i++) if (k < 0 && table[i].ch === rec.ch) k = i;
      if (k < 0) table.push(made);
      else table[k] = made;
    }
  }
  const out = [shapeOf(F, "", ".notdef", notdef(F), false)];
  for (const g of table) out.push(g);
  return out;
}
