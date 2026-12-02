import { lens } from "../lensbench.grammar.js";

// Refused: the stop must be a flat surface.
export default ($) => lens("curvedstop")
  .param("sensor", { value: 43.27, min: 5, max: 120 })
  .param("fnumber", { value: 4, min: 0.7, max: 22 })
  .param("objdist", { value: 1000000, min: 150, max: 1000000 })
  .surface({ radius: 60, t: 5, glass: "517642", size: 12, stop: true })
  .surface({ radius: -60, glass: "air", size: 12 });
