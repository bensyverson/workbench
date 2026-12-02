import { face } from "../grotesk.grammar.js";

// A black weight: the stem at its practical maximum for this width; rounder forms keep the counters from closing.
export default ($) => face("black")
  .param("xHeight", { value: 520, min: 300, max: 700 })
  .param("capHeight", { value: 700, min: 450, max: 900 })
  .param("ascender", { value: 740, min: 450, max: 950 })
  .param("descender", { value: -190, min: -400, max: -50 })
  .param("stem", { value: 168, min: 24, max: 200 })
  .param("contrast", { value: 0.2, min: 0, max: 0.7 })
  .param("roundness", { value: 0.6, min: 0, max: 1 })
  .param("width", { value: 1.2, min: 0.6, max: 1.7 })
  .param("slant", { value: 0, min: 0, max: 20 })
  .param("overshoot", { value: 16, min: 0, max: 40 })
  .param("serif", { value: 0, min: 0, max: 1 })
  .param("bearing", { value: 34, min: 10, max: 160 })
  .param("tracking", { value: 0, min: -60, max: 120 })
  .param("aStorey", { value: 2, min: 1, max: 2 })
  .param("gStorey", { value: 1, min: 1, max: 2 })
  .kern([
    { pair: "AV", value: -60 }, { pair: "AW", value: -40 }, { pair: "AY", value: -60 }, { pair: "AT", value: -60 },
    { pair: "VA", value: -60 }, { pair: "WA", value: -40 }, { pair: "YA", value: -60 }, { pair: "TA", value: -60 },
    { pair: "LT", value: -90 }, { pair: "LV", value: -90 }, { pair: "LY", value: -90 }, { pair: "To", value: -70 },
    { pair: "Ta", value: -70 }, { pair: "Te", value: -70 }, { pair: "Tr", value: -50 }, { pair: "Tu", value: -50 },
    { pair: "Ty", value: -60 }, { pair: "Va", value: -40 }, { pair: "Ve", value: -40 }, { pair: "Vo", value: -40 },
    { pair: "Yo", value: -60 }, { pair: "Ye", value: -60 }, { pair: "Wa", value: -30 }, { pair: "P.", value: -90 },
    { pair: "r,", value: -50 }, { pair: "r.", value: -50 },
  ]);
