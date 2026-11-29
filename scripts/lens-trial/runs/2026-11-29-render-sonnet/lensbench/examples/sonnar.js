// Sonnar, f/2.
// L. Bertele (Zeiss Ikon), US Patent 1,998,704, "Photographic objective", filed 1932-08-31, granted 1935-04-23, Example I.
// Radii, thicknesses and glasses are published; the stop position, field and semi-diameters are derived.
import { lens } from "../lensbench.grammar.js";

export default () => lens("sonnar")
  .field(10)
  .aperture(2)
  .film({ width: 36, height: 24 })
  .surface({ radius: 57.0, thickness: 8.0, glass: "619605", semiDiameter: 34.5 })
  .surface({ radius: 146.3, thickness: 0.4, semiDiameter: 31.5 })
  .surface({ radius: 36.2, thickness: 10.0, glass: "671473", semiDiameter: 31.5 })
  .surface({ radius: 110.0, thickness: 6.0, glass: "465657", semiDiameter: 25.5 })
  .surface({ radius: -300.0, thickness: 6.8, glass: "689312", semiDiameter: 21.5 })
  .surface({ radius: 23.7, thickness: 7.5, semiDiameter: 18.0 })
  .surface({ thickness: 7.5, semiDiameter: 15.0, stop: true })
  .surface({ radius: 200.0, thickness: 2.0, glass: "565558", semiDiameter: 16.0 })
  .surface({ radius: 30.7, thickness: 12.0, glass: "671473", semiDiameter: 16.5 })
  .surface({ radius: -152.64, semiDiameter: 17.0 });
