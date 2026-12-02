// The whole face from F: every covered character, the glyphs the Program adds or replaces, and the .notdef.
import { LOWER } from "./lower.js";
import { UPPER } from "./upper.js";
import { DIGITS, MARKS, notdef } from "./digits.js";
import { customGlyph } from "./custom.js";
import { bounds, shear, shift, pathData } from "./prims.js";

/** Glyphs.app names for the characters the face covers (the .glyphs export uses them). */
export const GLYPH_NAMES = {
  " ": "space", ".": "period", ",": "comma", "-": "hyphen", ":": "colon", "!": "exclam", "'": "quotesingle",
  0: "zero", 1: "one", 2: "two", 3: "three", 4: "four", 5: "five", 6: "six", 7: "seven", 8: "eight", 9: "nine",
};
export const nameOf = (ch) => GLYPH_NAMES[ch] ?? ch;

// The order a font lists them in: .notdef, space, capitals, lowercase, digits, marks.
export const CHARSET = [
  " ", ...Object.keys(UPPER), ...Object.keys(LOWER), ...Object.keys(DIGITS), ...Object.keys(MARKS).filter((c) => c !== " "),
];
const RECIPES = { ...UPPER, ...LOWER, ...DIGITS, ...MARKS };

/** One recipe made into a glyph: slanted, then moved so its side bearings are the face's. */
function shape(F, ch, name, rec, custom) {
  let c = rec.c;
  if (F.tan !== 0) c = shear(c, F.tan);
  let adv;
  let lsb = 0, rsb = 0, b = { x0: 0, y0: 0, x1: 0, y1: 0 };
  if (c.length === 0) adv = rec.adv ?? 230 * F.w;
  else {
    b = bounds(c);
    lsb = F.sb * rec.l;
    rsb = F.sb * rec.r;
    c = shift(c, lsb - b.x0);
    adv = b.x1 - b.x0 + lsb + rsb;
  }
  return {
    ch, name, custom, adv, lsb, rsb,
    x0: lsb, x1: lsb + (b.x1 - b.x0), y0: b.y0, y1: b.y1,
    contours: c.length, nodes: c.reduce((n, k) => n + k.length, 0), d: pathData(c),
  };
}

/** Every glyph of the face, .notdef first. `calls` are the Program's own glyphs, which replace a covered character. */
export function buildFace(F, customs) {
  const made = new Map();
  for (const ch of CHARSET) made.set(ch, shape(F, ch, nameOf(ch), RECIPES[ch](F), false));
  for (const g of customs) {
    const rec = customGlyph(F, g);
    if (rec.ch !== "") made.set(rec.ch, shape(F, rec.ch, g.glyph, rec, true));
  }
  return [shape(F, "", ".notdef", notdef(F), false), ...made.values()];
}
