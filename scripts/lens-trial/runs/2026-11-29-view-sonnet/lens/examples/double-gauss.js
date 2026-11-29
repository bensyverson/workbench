import { lens } from "../lens.grammar.js";

// W. Merté (Carl Zeiss), US Patent 1,786,916, "Objective corrected spherically, chromatically, astigmatically, and for coma", filed 1928-09-07, granted 1930-12-30, Example 2 (Fig. 2)
// f = 100 mm. The stop position, field and semi-diameters are not published: they are derived (see the prescription).
// Surfaces run from the object side. Radius > 0: center of curvature toward the image; no radius: flat.
// thickness is the distance to the next surface; glass is what fills it. The image sits at the paraxial focus.

export default ($) => lens("double-gauss")
  .param("field", { value: 10, min: 0, max: 25 })
  .param("fnumber", { value: 1.4, min: 1.4, max: 22 })
  .format({ width: 36, height: 24 })
  .surface({ radius: 83.6, thickness: 10.75, glass: "642480", semi: 44.5 })
  .surface({ radius: 321, thickness: 1.65, glass: "air", semi: 41 })
  .surface({ radius: 44.8, thickness: 15.55, glass: "623569", semi: 40.5 })
  .surface({ radius: -1150, thickness: 5.05, glass: "576412", semi: 31 })
  .surface({ radius: 28.3, thickness: 9.45, glass: "air", semi: 27.5 })
  .surface({ stop: true, thickness: 9.45, semi: 23.5 })
  .surface({ radius: -38.5, thickness: 5.05, glass: "673322", semi: 24.5 })
  .surface({ radius: 50.5, thickness: 21.22, glass: "642480", semi: 26 })
  .surface({ radius: -53.2, thickness: 0.97, glass: "air", semi: 33 })
  .surface({ radius: 106, thickness: 13.9, glass: "642480", semi: 33.5 })
  .surface({ radius: -120, glass: "air", semi: 33 });
