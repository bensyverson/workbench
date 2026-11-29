// Double Gauss (Biotar type), f/1.4.
// W. Merté (Carl Zeiss), US Patent 1,786,916, "Objective corrected spherically, chromatically, astigmatically, and for coma", filed 1928-09-07, granted 1930-12-30, Example 2 (Fig. 2).
// Radii, thicknesses and glasses are published; the stop position, field and semi-diameters are derived.
import { lens } from "../lensbench.grammar.js";

export default () => lens("double-gauss")
  .field(10)
  .aperture(1.4)
  .film({ width: 36, height: 24 })
  .surface({ radius: 83.6, thickness: 10.75, glass: "642480", semiDiameter: 44.5 })
  .surface({ radius: 321.0, thickness: 1.65, semiDiameter: 41.0 })
  .surface({ radius: 44.8, thickness: 15.55, glass: "623569", semiDiameter: 40.5 })
  .surface({ radius: -1150.0, thickness: 5.05, glass: "576412", semiDiameter: 31.0 })
  .surface({ radius: 28.3, thickness: 9.45, semiDiameter: 27.5 })
  .surface({ thickness: 9.45, semiDiameter: 23.5, stop: true })
  .surface({ radius: -38.5, thickness: 5.05, glass: "673322", semiDiameter: 24.5 })
  .surface({ radius: 50.5, thickness: 21.22, glass: "642480", semiDiameter: 26.0 })
  .surface({ radius: -53.2, thickness: 0.97, semiDiameter: 33.0 })
  .surface({ radius: 106.0, thickness: 13.9, glass: "642480", semiDiameter: 33.5 })
  .surface({ radius: -120.0, semiDiameter: 33.0 });
