import { lens } from "../lensbench.grammar.js";

// Refused: a lens declares sensor, fnumber and objdist.
export default ($) => lens("noparam")
  .param("sensor", { value: 43.27, min: 5, max: 120 })
  .surface({ radius: 0, t: 5, glass: "air", size: 8, stop: true })
  .surface({ radius: 60, t: 5, glass: "517642", size: 12 })
  .surface({ radius: -60, glass: "air", size: 12 });
