// The scene task's entry signatures: what each Bench function takes and gives. The harness owns this file; a leg reads
// a copy and may propose another signature in proposals.js. The types are kit/define's (API.md, "Types").
import { list, struct, enumOf } from "../../../../kit/define/index.js";

const LENS = struct({ focal: "f64", aperture: "f64", focus: "f64", sensor: "f64" });
/** A camera as numbers: what the original's camera() holds beside its two functions. */
const CAMERA = struct({ eye: "f64", scale: "f64" });
const SHAPE = struct({ kind: enumOf(["ball", "card", "cone", "lamp"]), x: "f64", y: "f64", z: "f64", size: "f64", color: "str" });
const SHAPES = list(SHAPE, 12);

/** @type {Record<string, { group: "first" | "further", from: string, params: Array<[string, unknown]>, returns: unknown, note: string }>} */
export const entries = {
  camera: { group: "first", from: "optics.js", params: [["lens", LENS], ["eye", "f64"]], returns: CAMERA, note: "camera(lens, eye) without its two functions: eye and scale. The functions are the entries blurAt and limits." },
  blurAt: { group: "first", from: "optics.js", params: [["lens", LENS], ["d", "f64"]], returns: "f64", note: "what the original's camera(lens, eye).blur(d) returns." },
  limits: { group: "first", from: "optics.js", params: [["lens", LENS]], returns: struct({ near: "f64", far: "f64" }), note: "what the original's camera(lens, eye).limits() returns." },
  project: { group: "first", from: "optics.js", params: [["cam", CAMERA], ["shape", SHAPE]], returns: struct({ u: "f64", v: "f64", r: "f64" }), note: "project(cam, shape)." },
  depthAt: { group: "first", from: "optics.js", params: [["shapes", SHAPES], ["lens", LENS], ["eye", "f64"], ["backdrop", "f64"], ["u", "f64"], ["v", "f64"]], returns: "f64", note: "depthAt(shapes, lens, eye, backdrop, u, v)." },
  pixelLevels: { group: "first", from: "optics.js", params: [["shapes", SHAPES], ["lens", LENS], ["eye", "f64"], ["backdrop", "f64"], ["i", "f64"], ["j", "f64"]], returns: list("f64", 3), note: "one pixel of photograph's picture, column i (0 to 63) of row j (0 to 47): its red, green and blue as the whole numbers 0 to 255 that its six hex digits write. Not a function of the original; a renderer that draws one pixel at a time would call it." },
  photograph: { group: "further", from: "optics.js", params: [["shapes", SHAPES], ["lens", LENS], ["eye", "f64"], ["backdrop", "f64"]], returns: list("str", 48), note: "photograph(shapes, lens, eye, backdrop): 48 rows, each 64 pixels of six lowercase hex digits. A color is \"#\" and six hex digits." },
};
