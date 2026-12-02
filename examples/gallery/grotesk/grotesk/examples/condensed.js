import { face } from "../grotesk.grammar.js";

// A condensed face: every glyph narrowed by one number, with the stems kept at text weight.
export default ($) => face("condensed")
  .param("xHeight", { value: 520, min: 300, max: 700 })
  .param("capHeight", { value: 720, min: 450, max: 900 })
  .param("ascender", { value: 770, min: 450, max: 950 })
  .param("descender", { value: -200, min: -400, max: -50 })
  .param("stem", { value: 78, min: 24, max: 200 })
  .param("contrast", { value: 0.1, min: 0, max: 0.7 })
  .param("roundness", { value: 0.7, min: 0, max: 1 })
  .param("width", { value: 0.72, min: 0.6, max: 1.7 })
  .param("slant", { value: 0, min: 0, max: 20 })
  .param("overshoot", { value: 12, min: 0, max: 40 })
  .param("serif", { value: 0, min: 0, max: 1 })
  .param("bearing", { value: 38, min: 10, max: 160 })
  .param("tracking", { value: 0, min: -60, max: 120 })
  .param("aStorey", { value: 2, min: 1, max: 2 })
  .param("gStorey", { value: 1, min: 1, max: 2 })
  .kern([
    { pair: "AV", value: -50 }, { pair: "AW", value: -35 }, { pair: "AY", value: -50 }, { pair: "AT", value: -50 },
    { pair: "VA", value: -50 }, { pair: "WA", value: -35 }, { pair: "YA", value: -50 }, { pair: "TA", value: -50 },
    { pair: "LT", value: -60 }, { pair: "LV", value: -60 }, { pair: "LY", value: -60 }, { pair: "To", value: -55 },
    { pair: "Ta", value: -55 }, { pair: "Te", value: -55 }, { pair: "Tr", value: -35 }, { pair: "Tu", value: -35 },
    { pair: "Ty", value: -40 }, { pair: "Va", value: -30 }, { pair: "Ve", value: -30 }, { pair: "Vo", value: -30 },
    { pair: "Yo", value: -40 }, { pair: "Ye", value: -40 }, { pair: "Wa", value: -20 }, { pair: "P.", value: -60 },
    { pair: "r,", value: -40 }, { pair: "r.", value: -40 },
  ]);
