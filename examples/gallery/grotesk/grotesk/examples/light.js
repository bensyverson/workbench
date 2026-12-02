import { face } from "../grotesk.grammar.js";

// A light weight: a thin stem, almost no contrast, a little more air between letters.
export default ($) => face("light")
  .param("xHeight", { value: 500, min: 300, max: 700 })
  .param("capHeight", { value: 700, min: 450, max: 900 })
  .param("ascender", { value: 750, min: 450, max: 950 })
  .param("descender", { value: -200, min: -400, max: -50 })
  .param("stem", { value: 44, min: 24, max: 200 })
  .param("contrast", { value: 0.06, min: 0, max: 0.7 })
  .param("roundness", { value: 0.75, min: 0, max: 1 })
  .param("width", { value: 1, min: 0.6, max: 1.7 })
  .param("slant", { value: 0, min: 0, max: 20 })
  .param("overshoot", { value: 10, min: 0, max: 40 })
  .param("serif", { value: 0, min: 0, max: 1 })
  .param("bearing", { value: 62, min: 10, max: 160 })
  .param("tracking", { value: 0, min: -60, max: 120 })
  .param("aStorey", { value: 2, min: 1, max: 2 })
  .param("gStorey", { value: 1, min: 1, max: 2 })
  .kern([
    { pair: "AV", value: -60 }, { pair: "AW", value: -40 }, { pair: "AY", value: -60 }, { pair: "AT", value: -60 },
    { pair: "VA", value: -60 }, { pair: "WA", value: -40 }, { pair: "YA", value: -60 }, { pair: "TA", value: -60 },
    { pair: "LT", value: -70 }, { pair: "LV", value: -70 }, { pair: "LY", value: -70 }, { pair: "To", value: -70 },
    { pair: "Ta", value: -70 }, { pair: "Te", value: -70 }, { pair: "Tr", value: -40 }, { pair: "Tu", value: -40 },
    { pair: "Ty", value: -50 }, { pair: "Va", value: -30 }, { pair: "Ve", value: -30 }, { pair: "Vo", value: -30 },
    { pair: "Yo", value: -50 }, { pair: "Ye", value: -50 }, { pair: "Wa", value: -20 }, { pair: "P.", value: -70 },
    { pair: "r,", value: -50 }, { pair: "r.", value: -50 },
  ]);
