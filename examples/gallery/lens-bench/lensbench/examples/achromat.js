import { lens } from "../lensbench.grammar.js";

// A cemented achromatic doublet, f about 100: a BK7 crown and an F2 flint, with the stop in front.
// Switch to three wavelengths (F d C) to see the color correction, and compare with the singlet.
export default ($) => lens("achromat")
  .param("sensor", { value: 21.64, min: 5, max: 120 })
  .param("fnumber", { value: 5.6, min: 0.7, max: 22 })
  .param("objdist", { value: 1000000, min: 150, max: 1000000 })
  .surface({ radius: 0, t: 8, glass: "air", size: 12, stop: true })
  .surface({ radius: 44.8, t: 6, glass: "517642", size: 14 })
  .surface({ radius: -44.8, t: 3, glass: "620364", size: 14 })
  .surface({ radius: -800, glass: "air", size: 14 });
