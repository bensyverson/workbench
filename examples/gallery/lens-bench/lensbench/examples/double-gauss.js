import { lens } from "../lensbench.grammar.js";

// W. Merté, US 1,786,916 (1930), Example 2: a Biotar-type Double Gauss, f = 100. The radii, thicknesses and glasses are the patent's;
// the semi-diameters are chosen here to clear the air gaps, which limits it to about f/1.6 (the patent states f/1.4).
export default ($) => lens("doublegauss")
  .param("sensor", { value: 43.27, min: 5, max: 120 })
  .param("fnumber", { value: 2, min: 0.7, max: 22 })
  .param("objdist", { value: 1000000, min: 150, max: 1000000 })
  .surface({ radius: 83.6, t: 10.75, glass: "642480", size: 44.5 })
  .surface({ radius: 321.0, t: 1.65, glass: "air", size: 41.0 })
  .surface({ radius: 44.8, t: 15.55, glass: "623569", size: 40.5 })
  .surface({ radius: -1150.0, t: 5.05, glass: "576412", size: 31.0 })
  .surface({ radius: 28.3, t: 9.45, glass: "air", size: 20.5 })
  .surface({ radius: 0, t: 9.45, glass: "air", size: 20.5, stop: true })
  .surface({ radius: -38.5, t: 5.05, glass: "673322", size: 20.5 })
  .surface({ radius: 50.5, t: 21.22, glass: "642480", size: 26.0 })
  .surface({ radius: -53.2, t: 0.97, glass: "air", size: 33.0 })
  .surface({ radius: 106.0, t: 13.9, glass: "642480", size: 33.5 })
  .surface({ radius: -120.0, glass: "air", size: 33.0 });
