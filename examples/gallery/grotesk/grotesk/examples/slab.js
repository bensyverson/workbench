import { face } from "../grotesk.grammar.js";

// Slab serifs on the main stems: the serif number is the overhang, 0 for none, 1 for long.
export default ($) => face("slab")
  .param("xHeight", { value: 500, min: 300, max: 700 })
  .param("capHeight", { value: 700, min: 450, max: 900 })
  .param("ascender", { value: 760, min: 450, max: 950 })
  .param("descender", { value: -210, min: -400, max: -50 })
  .param("stem", { value: 88, min: 24, max: 200 })
  .param("contrast", { value: 0.08, min: 0, max: 0.7 })
  .param("roundness", { value: 0.75, min: 0, max: 1 })
  .param("width", { value: 1, min: 0.6, max: 1.7 })
  .param("slant", { value: 0, min: 0, max: 20 })
  .param("overshoot", { value: 12, min: 0, max: 40 })
  .param("serif", { value: 0.7, min: 0, max: 1 })
  .param("bearing", { value: 44, min: 10, max: 160 })
  .param("tracking", { value: 4, min: -60, max: 120 })
  .param("aStorey", { value: 2, min: 1, max: 2 })
  .param("gStorey", { value: 2, min: 1, max: 2 })
  .kern([
    { pair: "AV", value: -50 }, { pair: "AW", value: -40 }, { pair: "AY", value: -50 }, { pair: "AT", value: -50 },
    { pair: "VA", value: -50 }, { pair: "WA", value: -40 }, { pair: "YA", value: -50 }, { pair: "TA", value: -50 },
    { pair: "LT", value: -60 }, { pair: "LV", value: -60 }, { pair: "LY", value: -60 }, { pair: "To", value: -50 },
    { pair: "Ta", value: -50 }, { pair: "Te", value: -50 }, { pair: "Tr", value: -30 }, { pair: "Tu", value: -30 },
    { pair: "Ty", value: -40 }, { pair: "Va", value: -30 }, { pair: "Ve", value: -30 }, { pair: "Vo", value: -30 },
    { pair: "Yo", value: -40 }, { pair: "Ye", value: -40 }, { pair: "Wa", value: -20 }, { pair: "P.", value: -60 },
    { pair: "r,", value: -40 }, { pair: "r.", value: -40 },
  ]);
