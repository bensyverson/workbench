// US 1,786,916 (Merte, 1930), Example 2: a Double Gauss of the Biotar type, f/1.4.
// Radii, thicknesses and glasses are the patent's. The stop's place, the field angle and the
// semi-diameters are not published: they are the prescription file's choices and derivations.
import { lensbench } from "../lensbench.grammar.js";

export default ($) => lensbench("double-gauss")
  .param("field", { value: 10, min: 0, max: 25 })
  .param("fnumber", { value: 1.4, min: 1, max: 22 })
  .image(36, 24)
  .surface(83.6, { thickness: 10.75, glass: "642480", semi: 44.5 })
  .surface(321.0, { thickness: 1.65, semi: 41.0 })
  .surface(44.8, { thickness: 15.55, glass: "623569", semi: 40.5 })
  .surface(-1150.0, { thickness: 5.05, glass: "576412", semi: 31.0 })
  .surface(28.3, { thickness: 9.45, semi: 27.5 })
  .surface(0, { thickness: 9.45, semi: 23.5, stop: true })
  .surface(-38.5, { thickness: 5.05, glass: "673322", semi: 24.5 })
  .surface(50.5, { thickness: 21.22, glass: "642480", semi: 26.0 })
  .surface(-53.2, { thickness: 0.97, semi: 33.0 })
  .surface(106.0, { thickness: 13.9, glass: "642480", semi: 33.5 })
  .surface(-120.0, { semi: 33.0 });
