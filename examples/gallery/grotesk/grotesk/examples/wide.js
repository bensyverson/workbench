import { face } from "../grotesk.grammar.js";

// An extended face: the same stems drawn wide, with open spacing for display sizes.
export default ($) => face("wide")
  .param("xHeight", { value: 480, min: 300, max: 700 })
  .param("capHeight", { value: 680, min: 450, max: 900 })
  .param("ascender", { value: 730, min: 450, max: 950 })
  .param("descender", { value: -200, min: -400, max: -50 })
  .param("stem", { value: 92, min: 24, max: 200 })
  .param("contrast", { value: 0.12, min: 0, max: 0.7 })
  .param("roundness", { value: 0.8, min: 0, max: 1 })
  .param("width", { value: 1.42, min: 0.6, max: 1.7 })
  .param("slant", { value: 0, min: 0, max: 20 })
  .param("overshoot", { value: 12, min: 0, max: 40 })
  .param("serif", { value: 0, min: 0, max: 1 })
  .param("bearing", { value: 64, min: 10, max: 160 })
  .param("tracking", { value: 14, min: -60, max: 120 })
  .param("aStorey", { value: 2, min: 1, max: 2 })
  .param("gStorey", { value: 1, min: 1, max: 2 })
  .kern([
    { pair: "AV", value: -90 }, { pair: "AW", value: -70 }, { pair: "AY", value: -90 }, { pair: "AT", value: -90 },
    { pair: "VA", value: -90 }, { pair: "WA", value: -70 }, { pair: "YA", value: -90 }, { pair: "TA", value: -90 },
    { pair: "LT", value: -110 }, { pair: "LV", value: -110 }, { pair: "LY", value: -110 }, { pair: "To", value: -100 },
    { pair: "Ta", value: -100 }, { pair: "Te", value: -100 }, { pair: "Tr", value: -70 }, { pair: "Tu", value: -70 },
    { pair: "Ty", value: -80 }, { pair: "Va", value: -60 }, { pair: "Ve", value: -60 }, { pair: "Vo", value: -60 },
    { pair: "Yo", value: -80 }, { pair: "Ye", value: -80 }, { pair: "Wa", value: -50 }, { pair: "P.", value: -110 },
    { pair: "r,", value: -80 }, { pair: "r.", value: -80 },
  ]);
