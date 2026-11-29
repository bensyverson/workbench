import { lens } from "../lens.grammar.js";

// Double Gauss (Biotar type), f/1.4, from W. Merté, US Patent 1,786,916, Example 2.
// Published: radii, thicknesses, air spaces, glass codes; EFL 100 mm, f/1.4.
// Derived (not published): the stop's place, the field angle (10 degrees), and each semi-diameter.
// Radius 0 is a flat surface (the prescription's null). The last thickness is absent: no back focal distance is given.
export default ($) =>
  lens("double-gauss")
    .param("field", { value: 10, min: 0, max: 20 })
    .param("fNumber", { value: 1.4, min: 0.9, max: 16 })
    .film({ half: 21.6 })
    .surface({ radius: 83.6, thickness: 10.75, glass: "642480", semi: 44.5 })
    .surface({ radius: 321.0, thickness: 1.65, glass: "air", semi: 41.0 })
    .surface({ radius: 44.8, thickness: 15.55, glass: "623569", semi: 40.5 })
    .surface({ radius: -1150.0, thickness: 5.05, glass: "576412", semi: 31.0 })
    .surface({ radius: 28.3, thickness: 9.45, glass: "air", semi: 27.5 })
    .surface({ radius: 0, thickness: 9.45, glass: "air", semi: 23.5, stop: true })
    .surface({ radius: -38.5, thickness: 5.05, glass: "673322", semi: 24.5 })
    .surface({ radius: 50.5, thickness: 21.22, glass: "642480", semi: 26.0 })
    .surface({ radius: -53.2, thickness: 0.97, glass: "air", semi: 33.0 })
    .surface({ radius: 106.0, thickness: 13.9, glass: "642480", semi: 33.5 })
    .surface({ radius: -120.0, glass: "air", semi: 33.0 });
