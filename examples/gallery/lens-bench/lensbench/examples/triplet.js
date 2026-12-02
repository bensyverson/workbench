import { lens } from "../lensbench.grammar.js";

// A Cooke triplet in the classic arrangement (positive, negative, positive; the stop between the last two), f about 49, f/3.5.
// Radii after the textbook 50 mm example, with catalog glasses near its indices.
export default ($) => lens("triplet")
  .param("sensor", { value: 43.27, min: 5, max: 120 })
  .param("fnumber", { value: 3.5, min: 0.7, max: 22 })
  .param("objdist", { value: 1000000, min: 150, max: 1000000 })
  .surface({ radius: 22.01, t: 3.259, glass: "620603", size: 9.5 })
  .surface({ radius: -435.76, t: 6.008, glass: "air", size: 9.5 })
  .surface({ radius: -22.213, t: 0.9742, glass: "620364", size: 7.0 })
  .surface({ radius: 20.292, t: 2.4, glass: "air", size: 7.0 })
  .surface({ radius: 0, t: 2.352, glass: "air", size: 6.5, stop: true })
  .surface({ radius: 79.684, t: 2.952, glass: "620603", size: 8.0 })
  .surface({ radius: -18.395, glass: "air", size: 8.0 });
