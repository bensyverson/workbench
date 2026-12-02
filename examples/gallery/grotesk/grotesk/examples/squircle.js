import { face } from "../grotesk.grammar.js";

// Squircles: roundness at 0 draws every bowl as a rounded square, the look of many grotesque display faces.
export default ($) => face("squircle")
  .param("xHeight", { value: 500, min: 300, max: 700 })
  .param("capHeight", { value: 700, min: 450, max: 900 })
  .param("ascender", { value: 750, min: 450, max: 950 })
  .param("descender", { value: -200, min: -400, max: -50 })
  .param("stem", { value: 92, min: 24, max: 200 })
  .param("contrast", { value: 0.1, min: 0, max: 0.7 })
  .param("roundness", { value: 0, min: 0, max: 1 })
  .param("width", { value: 1.05, min: 0.6, max: 1.7 })
  .param("slant", { value: 0, min: 0, max: 20 })
  .param("overshoot", { value: 8, min: 0, max: 40 })
  .param("serif", { value: 0, min: 0, max: 1 })
  .param("bearing", { value: 50, min: 10, max: 160 })
  .param("tracking", { value: 0, min: -60, max: 120 })
  .param("aStorey", { value: 2, min: 1, max: 2 })
  .param("gStorey", { value: 1, min: 1, max: 2 })
  .kern([
    { pair: "AV", value: -70 }, { pair: "AW", value: -50 }, { pair: "AY", value: -70 }, { pair: "AT", value: -70 },
    { pair: "VA", value: -70 }, { pair: "WA", value: -50 }, { pair: "YA", value: -70 }, { pair: "TA", value: -70 },
    { pair: "LT", value: -80 }, { pair: "LV", value: -80 }, { pair: "LY", value: -80 }, { pair: "To", value: -80 },
    { pair: "Ta", value: -80 }, { pair: "Te", value: -80 }, { pair: "Tr", value: -50 }, { pair: "Tu", value: -50 },
    { pair: "Ty", value: -60 }, { pair: "Va", value: -40 }, { pair: "Ve", value: -40 }, { pair: "Vo", value: -40 },
    { pair: "Yo", value: -60 }, { pair: "Ye", value: -60 }, { pair: "Wa", value: -30 }, { pair: "P.", value: -80 },
    { pair: "r,", value: -60 }, { pair: "r.", value: -60 },
  ]);
