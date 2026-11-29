import { lens } from "../lens.grammar.js";

// Sonnar, f/2, from L. Bertele, US Patent 1,998,704, Example I.
// Published: radii, thicknesses, air spaces, glass codes; EFL 100 mm, 1:2.
// Derived (not published): the stop's place, the field angle (10 degrees), and each semi-diameter.
// Radius 0 is a flat surface (the prescription's null). The last thickness is absent: no back focal distance is given.
export default ($) =>
  lens("sonnar")
    .param("field", { value: 10, min: 0, max: 20 })
    .param("fNumber", { value: 2, min: 0.9, max: 16 })
    .film({ half: 21.6 })
    .surface({ radius: 57.0, thickness: 8.0, glass: "619605", semi: 34.5 })
    .surface({ radius: 146.3, thickness: 0.4, glass: "air", semi: 31.5 })
    .surface({ radius: 36.2, thickness: 10.0, glass: "671473", semi: 31.5 })
    .surface({ radius: 110.0, thickness: 6.0, glass: "465657", semi: 25.5 })
    .surface({ radius: -300.0, thickness: 6.8, glass: "689312", semi: 21.5 })
    .surface({ radius: 23.7, thickness: 7.5, glass: "air", semi: 18.0 })
    .surface({ radius: 0, thickness: 7.5, glass: "air", semi: 15.0, stop: true })
    .surface({ radius: 200.0, thickness: 2.0, glass: "565558", semi: 16.0 })
    .surface({ radius: 30.7, thickness: 12.0, glass: "671473", semi: 16.5 })
    .surface({ radius: -152.64, glass: "air", semi: 17.0 });
