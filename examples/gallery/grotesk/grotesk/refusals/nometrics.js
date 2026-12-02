import { face } from "../grotesk.grammar.js";

// Refused: a glyph the Program draws must say which character it is.
export default ($) => face("nometrics")
  .param("xHeight", { value: 500, min: 300, max: 700 })
  .param("capHeight", { value: 700, min: 450, max: 900 })
  .param("ascender", { value: 750, min: 450, max: 950 })
  .param("descender", { value: -200, min: -400, max: -50 })
  .param("stem", { value: 84, min: 24, max: 200 })
  .param("contrast", { value: 0.12, min: 0, max: 0.7 })
  .param("roundness", { value: 0.7, min: 0, max: 1 })
  .param("width", { value: 1, min: 0.6, max: 1.7 })
  .param("slant", { value: 0, min: 0, max: 20 })
  .param("overshoot", { value: 12, min: 0, max: 40 })
  .param("serif", { value: 0, min: 0, max: 1 })
  .param("bearing", { value: 50, min: 10, max: 160 })
  .param("tracking", { value: 0, min: -60, max: 120 })
  .param("aStorey", { value: 2, min: 1, max: 2 })
  .param("gStorey", { value: 1, min: 1, max: 2 })
  .kern([])
  .glyph("lost")
    .stem({ x: 0, from: "baseline", to: "xHeight" });
