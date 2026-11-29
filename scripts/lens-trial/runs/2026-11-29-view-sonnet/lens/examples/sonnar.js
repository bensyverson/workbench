import { lens } from "../lens.grammar.js";

// L. Bertele (Zeiss Ikon), US Patent 1,998,704, "Photographic objective", filed 1932-08-31, granted 1935-04-23, Example I
// f = 100 mm. The stop position, field and semi-diameters are not published: they are derived (see the prescription).
// Surfaces run from the object side. Radius > 0: center of curvature toward the image; no radius: flat.
// thickness is the distance to the next surface; glass is what fills it. The image sits at the paraxial focus.

export default ($) => lens("sonnar")
  .param("field", { value: 10, min: 0, max: 25 })
  .param("fnumber", { value: 2, min: 2, max: 22 })
  .format({ width: 36, height: 24 })
  .surface({ radius: 57, thickness: 8, glass: "619605", semi: 34.5 })
  .surface({ radius: 146.3, thickness: 0.4, glass: "air", semi: 31.5 })
  .surface({ radius: 36.2, thickness: 10, glass: "671473", semi: 31.5 })
  .surface({ radius: 110, thickness: 6, glass: "465657", semi: 25.5 })
  .surface({ radius: -300, thickness: 6.8, glass: "689312", semi: 21.5 })
  .surface({ radius: 23.7, thickness: 7.5, glass: "air", semi: 18 })
  .surface({ stop: true, thickness: 7.5, semi: 15 })
  .surface({ radius: 200, thickness: 2, glass: "565558", semi: 16 })
  .surface({ radius: 30.7, thickness: 12, glass: "671473", semi: 16.5 })
  .surface({ radius: -152.64, glass: "air", semi: 17 });
