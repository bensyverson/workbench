import { lens } from "../lensbench.grammar.js";

// A biconvex BK7 singlet, f about 100, with the stop in front: the place to see spherical aberration, coma and color at their worst.
export default ($) => lens("singlet")
  .param("sensor", { value: 21.64, min: 5, max: 120 })
  .param("fnumber", { value: 5.6, min: 0.7, max: 22 })
  .param("objdist", { value: 1000000, min: 150, max: 1000000 })
  .surface({ radius: 0, t: 10, glass: "air", size: 12, stop: true })
  .surface({ radius: 104, t: 6, glass: "517642", size: 14 })
  .surface({ radius: -104, glass: "air", size: 14 });
