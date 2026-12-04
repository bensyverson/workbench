// @ts-nocheck: the reference's proposed signatures. Never given to a leg.
import { list, struct, enumOf, opt } from "kit/define";

const NODE = struct({ x: "f64", y: "f64", type: enumOf(["LINE", "CURVE", "OFFCURVE"]) });
const FLAT = struct({ nodes: list(NODE, 2048), ends: list("f64", 64) });

/** Contours from every node in one list and where each contour ends. */
const split = (r) => r.ends.map((end, i) => r.nodes.slice(i === 0 ? 0 : r.ends[i - 1], end));

const NESTED = "a list built at run time cannot cross a result inside a list item, so a list of contours is every node in one list and where each contour ends";
const CALLS = list(struct({ method: enumOf(["l", "arc"]), args: list("f64", 7) }), 4);

const CONTOUR = list(NODE, 64);
const CONTOURS = list(CONTOUR, 64);
const FACE = struct({
  x: "f64", C: "f64", A: "f64", D: "f64", s: "f64", t: "f64", wd: "f64", o: "f64", w: "f64", h: "f64", serif: "f64",
  sb: "f64", track: "f64", a2: "bool", g2: "bool", tan: "f64",
});
const RECIPE = struct({ nodes: list(NODE, 2048), ends: list("f64", 64), l: "f64", r: "f64" });
const MARK = struct({ nodes: list(NODE, 2048), ends: list("f64", 64), l: "f64", r: "f64", adv: opt("f64") });
const HEIGHT = enumOf(["descender", "baseline", "xMid", "xHeight", "capMid", "capHeight", "ascender"]);
const ARG = struct({ code: "f64", x: "f64", x0: "f64", x1: "f64", from: HEIGHT, to: HEIGHT, at: HEIGHT }, { optional: ["code", "x", "x0", "x1", "from", "to", "at"] });
const CUSTOM = struct({ glyph: "str", calls: list(struct({ slot: enumOf(["metrics", "stem", "bar", "ring", "arch"]), args: list(ARG, 1) }), 16) });
const DREW = struct({ ch: "str", nodes: list(NODE, 2048), ends: list("f64", 64), l: "f64", r: "f64" });

/** A recipe with its contours split again. */
const recipe = ({ nodes, ends, ...rest }) => ({ ...rest, c: split({ nodes, ends }) });
const byCharacter = "a dictionary of functions has no type: one function branches on the character; and ";

const flat = (params, calls) => ({ why: NESTED, params, returns: FLAT, calls, result: split });

export default {
  path: { why: "a builder object with methods has no type: the calls are a list of records", calls: "drawn", params: [["x", "f64"], ["y", "f64"], ["calls", CALLS]], returns: CONTOUR },
  ring: flat([["F", FACE], ["cx", "f64"], ["cy", "f64"], ["rx", "f64"], ["ry", "f64"]], "ringFlat"),
  shift: flat([["contours", CONTOURS], ["dx", "f64"], ["dy", opt("f64")]], "shiftFlat"),
  shear: flat([["contours", CONTOURS], ["tan", "f64"]], "shearFlat"),
  rot180: flat([["contours", CONTOURS], ["cx", "f64"], ["cy", "f64"]], "rot180Flat"),
  fromPathData: flat([["d", "str"]], "fromPathDataFlat"),
  LOWER: { why: byCharacter + NESTED, calls: "lowerFlat", params: [["F", FACE], ["ch", "str"]], returns: RECIPE, result: recipe },
  MARKS: { why: byCharacter + NESTED, calls: "markFlat", params: [["F", FACE], ["ch", "str"]], returns: MARK, result: recipe },
  notdef: { why: NESTED, calls: "notdefFlat", params: [["F", FACE]], returns: RECIPE, result: recipe },
  customGlyph: { why: NESTED, calls: "customFlat", params: [["F", FACE], ["g", CUSTOM]], returns: DREW, result: recipe },
};
