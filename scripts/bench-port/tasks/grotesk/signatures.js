// The grotesk task's entry signatures: each is what the original function takes and returns, as near as kit/define's
// types (API.md, "Types") can say it. An entry with `open` has no declared signature, because the types cannot say the
// original's shape; its note gives that shape, and a leg proposes one in proposals.js.
import { list, struct, enumOf, opt } from "../../../../kit/define/index.js";

const NODE = struct({ x: "f64", y: "f64", type: enumOf(["LINE", "CURVE", "OFFCURVE"]) });
const CONTOUR = list(NODE, 64);
const CONTOURS = list(CONTOUR, 64);
const PAIR = list("f64", 2);
/** The params faceOf reads: one number each. */
const VALUES = struct({
  xHeight: "f64", capHeight: "f64", ascender: "f64", descender: "f64", stem: "f64", contrast: "f64", roundness: "f64",
  width: "f64", slant: "f64", overshoot: "f64", serif: "f64", bearing: "f64", tracking: "f64", aStorey: "f64", gStorey: "f64",
});
/** What faceOf returns: the face every part and recipe reads. */
const FACE = struct({
  x: "f64", C: "f64", A: "f64", D: "f64", s: "f64", t: "f64", wd: "f64", o: "f64", w: "f64", h: "f64", serif: "f64",
  sb: "f64", track: "f64", a2: "bool", g2: "bool", tan: "f64",
});
const HEIGHT = enumOf(["descender", "baseline", "xMid", "xHeight", "capMid", "capHeight", "ascender"]);
/** One call's argument: which fields it holds depends on the call's slot. */
const ARG = struct(
  { code: "f64", x: "f64", x0: "f64", x1: "f64", from: HEIGHT, to: HEIGHT, at: HEIGHT },
  { optional: ["code", "x", "x0", "x1", "from", "to", "at"] },
);
const CALL = struct({ slot: enumOf(["metrics", "stem", "bar", "ring", "arch"]), args: list(ARG, 1) });
/** A glyph the Program draws, as its record holds it. */
const CUSTOM = struct({ glyph: "str", calls: list(CALL, 16) });
/** A recipe's result. `adv` is the advance of a glyph with nothing drawn. */
const RECIPE = struct({ c: CONTOURS, l: "f64", r: "f64", adv: "f64" }, { optional: ["adv"] });
const GLYPH = struct({
  ch: "str", name: "str", custom: "bool", adv: "f64", lsb: "f64", rsb: "f64", x0: "f64", x1: "f64", y0: "f64", y1: "f64",
  contours: "f64", nodes: "f64", d: "str",
});

/** @type {Record<string, import("../../checker/spec.js").Signature | import("../../checker/spec.js").OpenSignature>} */
export const entries = {
  path: {
    group: "first", from: "prims.js",
    open: "it returns a builder object whose methods change it, and the kit's types cannot say an object of functions",
    note: "The original, path(x, y), returns a builder object whose methods l(px, py) and arc(cx, cy, rx, ry, a0, a1, h) append nodes and return the builder, and whose done() returns the contour (a list of { x, y, type }). The checker's arguments are (x, y, calls): calls is a list of up to 4 { method: \"l\" | \"arc\", args: [numbers, in the method's order] }, and its expected result is what path(x, y), those methods in order and done() return.",
  },
  poly: { group: "first", from: "prims.js", params: [["pts", list(PAIR, 32)]], returns: CONTOUR, note: "poly(pts): each point is a pair [x, y]." },
  ring: { group: "first", from: "prims.js", params: [["F", FACE], ["cx", "f64"], ["cy", "f64"], ["rx", "f64"], ["ry", "f64"]], returns: CONTOURS, note: "ring(F, cx, cy, rx, ry)." },
  band: { group: "first", from: "prims.js", params: [["F", FACE], ["cx", "f64"], ["cy", "f64"], ["rx", "f64"], ["ry", "f64"], ["a0", "f64"], ["a1", "f64"]], returns: CONTOUR, note: "band(F, cx, cy, rx, ry, a0, a1)." },
  shift: { group: "first", from: "prims.js", params: [["contours", CONTOURS], ["dx", "f64"], ["dy", opt("f64")]], returns: CONTOURS, note: "shift(contours, dx, dy = 0): dy may be empty, and then means 0." },
  shear: { group: "first", from: "prims.js", params: [["contours", CONTOURS], ["tan", "f64"]], returns: CONTOURS, note: "shear(contours, tan)." },
  rot180: { group: "first", from: "prims.js", params: [["contours", CONTOURS], ["cx", "f64"], ["cy", "f64"]], returns: CONTOURS, note: "rot180(contours, cx, cy)." },
  bounds: { group: "first", from: "prims.js", params: [["contours", CONTOURS]], returns: struct({ x0: "f64", y0: "f64", x1: "f64", y1: "f64" }), note: "bounds(contours)." },
  pathData: { group: "first", from: "prims.js", params: [["contours", CONTOURS]], returns: "str", note: "pathData(contours). The string must be equal, character for character." },
  fromPathData: { group: "first", from: "prims.js", params: [["d", "str"]], returns: CONTOURS, note: "fromPathData(d). The checker's strings are ones pathData writes." },
  faceOf: { group: "first", from: "face.js", params: [["v", VALUES]], returns: FACE, note: "faceOf(v)." },
  LOWER: {
    group: "further", from: "lower.js",
    open: "it is an object of functions keyed by character, and the kit's types have neither a dictionary nor a function",
    note: "The original is an object of functions keyed by character, LOWER = { a: (F) => ({ c, l, r }), … , z: … }, selected as LOWER[ch](F). The checker's arguments are (F, ch): F as faceOf returns it, ch one of the 26 lowercase letters; its expected result is LOWER[ch](F): { c: list of contours, l, r }.",
  },
  MARKS: {
    group: "further", from: "digits.js",
    open: "it is an object of functions keyed by character, and the kit's types have neither a dictionary nor a function",
    note: "The original is an object of functions keyed by character, MARKS, selected as MARKS[ch](F). The checker's arguments are (F, ch), ch one of \" \" . , - : ! '; its expected result is MARKS[ch](F): { c: list of contours, l, r, adv }, where only the space has an adv.",
  },
  notdef: { group: "further", from: "digits.js", params: [["F", FACE]], returns: RECIPE, note: "notdef(F)." },
  customGlyph: { group: "further", from: "custom.js", params: [["F", FACE], ["g", CUSTOM]], returns: struct({ ch: "str", c: CONTOURS, l: "f64", r: "f64" }), note: "customGlyph(F, g)." },
  nameOf: { group: "further", from: "build.js", params: [["ch", "str"]], returns: "str", note: "nameOf(ch): ch is one character or empty." },
  buildFace: { group: "further", from: "build.js", params: [["F", FACE], ["customs", list(CUSTOM, 16)]], returns: list(GLYPH, 200), note: "buildFace(F, customs), with UPPER and DIGITS taken as empty: the face is .notdef, the space, the lowercase and the marks, then the characters only the customs draw. Each glyph's d must be equal, character for character." },
};
