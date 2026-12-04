import { list, struct, enumOf, opt } from "kit/define";

const NODE = struct({ x: "f64", y: "f64", type: enumOf(["LINE", "CURVE", "OFFCURVE"]) });
const CONTOUR = list(NODE, 64);
// One builder call: "l" takes two numbers, "arc" seven, in the method's order.
const CALL = struct({ method: enumOf(["l", "arc"]), args: list("f64", 7) });
const LETTER = enumOf(["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z"]);
const MARK = enumOf([" ", ".", ",", "-", ":", "!", "'"]);
const FACE = struct({
  x: "f64", C: "f64", A: "f64", D: "f64", s: "f64", t: "f64", wd: "f64", o: "f64", w: "f64", h: "f64", serif: "f64",
  sb: "f64", track: "f64", a2: "bool", g2: "bool", tan: "f64",
});
const CONTOURS = list(CONTOUR, 64);

export default {
  path: {
    why: "path(x, y) returns a builder object whose methods change it; the kit's types cannot say an object of functions. The builder's calls are passed as a list instead, and the contour is returned once done() has closed it.",
    params: [["x", "f64"], ["y", "f64"], ["calls", list(CALL, 4)]],
    returns: CONTOUR,
    calls: "pathOf",
  },
  LOWER: {
    why: "LOWER is an object of functions keyed by letter. The kit's types have no dictionary and no function, so the letter is an argument and the dispatch is inside lowerOf.",
    params: [["F", FACE], ["ch", LETTER]],
    returns: struct({ c: CONTOURS, l: "f64", r: "f64" }),
    calls: "lowerOf",
  },
  MARKS: {
    why: "MARKS is an object of functions keyed by character, like LOWER. Only the space has an adv, so the result's adv is optional.",
    params: [["F", FACE], ["ch", MARK]],
    returns: struct({ c: CONTOURS, l: "f64", r: "f64", adv: opt("f64") }),
    calls: "markOf",
  },
};
