import { face } from "../grotesk.grammar.js";

// An oblique with single-storey a and a rounder cut: the slant is one number, the a one switch.
export default ($) => face("italic")
  .param("xHeight", { value: 500, min: 300, max: 700 })
  .param("capHeight", { value: 700, min: 450, max: 900 })
  .param("ascender", { value: 750, min: 450, max: 950 })
  .param("descender", { value: -200, min: -400, max: -50 })
  .param("stem", { value: 82, min: 24, max: 200 })
  .param("contrast", { value: 0.12, min: 0, max: 0.7 })
  .param("roundness", { value: 0.82, min: 0, max: 1 })
  .param("width", { value: 0.94, min: 0.6, max: 1.7 })
  .param("slant", { value: 11, min: 0, max: 20 })
  .param("overshoot", { value: 12, min: 0, max: 40 })
  .param("serif", { value: 0, min: 0, max: 1 })
  .param("bearing", { value: 48, min: 10, max: 160 })
  .param("tracking", { value: 0, min: -60, max: 120 })
  .param("aStorey", { value: 1, min: 1, max: 2 })
  .param("gStorey", { value: 1, min: 1, max: 2 })
  .kern([
    { pair: "AV", value: -70 }, { pair: "AW", value: -50 }, { pair: "AY", value: -70 }, { pair: "AT", value: -70 },
    { pair: "VA", value: -70 }, { pair: "WA", value: -50 }, { pair: "YA", value: -70 }, { pair: "TA", value: -70 },
    { pair: "LT", value: -80 }, { pair: "LV", value: -80 }, { pair: "LY", value: -80 }, { pair: "To", value: -70 },
    { pair: "Ta", value: -70 }, { pair: "Te", value: -70 }, { pair: "Tr", value: -50 }, { pair: "Tu", value: -50 },
    { pair: "Ty", value: -60 }, { pair: "Va", value: -40 }, { pair: "Ve", value: -40 }, { pair: "Vo", value: -40 },
    { pair: "Yo", value: -60 }, { pair: "Ye", value: -60 }, { pair: "Wa", value: -30 }, { pair: "P.", value: -80 },
    { pair: "r,", value: -60 }, { pair: "r.", value: -60 },
  ]);
