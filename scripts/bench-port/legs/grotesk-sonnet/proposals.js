import { list, struct, enumOf, opt } from "kit/define";

const NODE = struct({ x: "f64", y: "f64", type: enumOf(["LINE", "CURVE", "OFFCURVE"]) });
const CONTOUR = list(NODE, 64);
const FACE = struct({
  x: "f64", C: "f64", A: "f64", D: "f64", s: "f64", t: "f64", wd: "f64", o: "f64", w: "f64", h: "f64", serif: "f64",
  sb: "f64", track: "f64", a2: "bool", g2: "bool", tan: "f64",
});
const HEIGHT = enumOf(["descender", "baseline", "xMid", "xHeight", "capMid", "capHeight", "ascender"]);
const ARG = struct(
  { code: "f64", x: "f64", x0: "f64", x1: "f64", from: HEIGHT, to: HEIGHT, at: HEIGHT },
  { optional: ["code", "x", "x0", "x1", "from", "to", "at"] },
);
const CALL = struct({ slot: enumOf(["metrics", "stem", "bar", "ring", "arch"]), args: list(ARG, 1) });
const CUSTOM = struct({ glyph: "str", calls: list(CALL, 16) });

// A list of contours as flat nodes plus the index each contour ends at.
const NODES = list(NODE, 4096);
const ENDS = list("f64", 64);
const group = (v) => v.ends.map((end, i) => v.nodes.slice(i === 0 ? 0 : v.ends[i - 1], end));
const FLAT = struct({ nodes: NODES, ends: ENDS });
const WHY = "a list of contours built at run time cannot be returned unless its outer list is copied from a declared input of that type, and this function has none; so the result is the nodes in one list and where each contour ends";
const RECIPE = struct({ nodes: NODES, ends: ENDS, l: "f64", r: "f64" });
const recipe = (v) => ({ c: group(v), l: v.l, r: v.r });

export default {
  path: {
    why: "the original returns a builder object of methods; the types cannot say an object of functions, so the calls come in as data",
    params: [["x", "f64"], ["y", "f64"], ["calls", list(struct({ method: enumOf(["l", "arc"]), args: list("f64", 7) }), 4)]],
    returns: CONTOUR,
  },
  ring: {
    why: WHY,
    params: [["F", FACE], ["cx", "f64"], ["cy", "f64"], ["rx", "f64"], ["ry", "f64"]],
    returns: FLAT,
    calls: "ringFlat",
    result: (v) => group(v),
  },
  fromPathData: { why: WHY, params: [["d", "str"]], returns: FLAT, calls: "fromPathFlat", result: (v) => group(v) },
  LOWER: {
    why: "a dictionary of functions, so one function of the character; and " + WHY,
    params: [["F", FACE], ["ch", "str"]],
    returns: RECIPE,
    calls: "lowerFlat",
    result: recipe,
  },
  MARKS: {
    why: "a dictionary of functions, so one function of the character; and " + WHY,
    params: [["F", FACE], ["ch", "str"]],
    returns: struct({ nodes: NODES, ends: ENDS, l: "f64", r: "f64", adv: opt("f64") }),
    calls: "marksFlat",
    result: (v) => ({ ...recipe(v), adv: v.adv }),
  },
  notdef: { why: WHY, params: [["F", FACE]], returns: RECIPE, calls: "notdefFlat", result: recipe },
  customGlyph: {
    why: WHY,
    params: [["F", FACE], ["g", CUSTOM]],
    returns: struct({ ch: "str", nodes: NODES, ends: ENDS, l: "f64", r: "f64" }),
    calls: "customFlat",
    result: (v) => ({ ch: v.ch, ...recipe(v) }),
  },
};
