import { lens } from "../lens.grammar.js";

// Double Gauss (Biotar type), f/1.4: W. Merte, US Patent 1,786,916 (1930), Example 2.
// Published: radii, thicknesses, air spaces, nd and vd of each glass, f = 100 mm, 1:1.4.
// Not published, chosen or derived: the stop's position, the field angle (10 deg) and each size.

export default ($) => lens("Double Gauss (Biotar type), f/1-4")
  .param("fNumber", { value: 1.4, min: 1, max: 22 })
  .param("fieldAngle", { value: 10, min: 0, max: 21 })
  .param("imageHeight", { value: 24, min: 1, max: 60 })
  .surface({ radius: 83.6, thickness: 10.75, glass: "642480", size: 44.5 })
  .surface({ radius: 321.0, thickness: 1.65, glass: "air", size: 41.0 })
  .surface({ radius: 44.8, thickness: 15.55, glass: "623569", size: 40.5 })
  .surface({ radius: -1150.0, thickness: 5.05, glass: "576412", size: 31.0 })
  .surface({ radius: 28.3, thickness: 9.45, glass: "air", size: 27.5 })
  .surface({ thickness: 9.45, glass: "air", size: 23.5, stop: true })
  .surface({ radius: -38.5, thickness: 5.05, glass: "673322", size: 24.5 })
  .surface({ radius: 50.5, thickness: 21.22, glass: "642480", size: 26.0 })
  .surface({ radius: -53.2, thickness: 0.97, glass: "air", size: 33.0 })
  .surface({ radius: 106.0, thickness: 13.9, glass: "642480", size: 33.5 })
  .surface({ radius: -120.0, glass: "air", size: 33.0 });
