// US 1,998,704 (Bertele, 1935), Example I: a Sonnar, f/2.
// Radii, thicknesses and glasses are the patent's. The stop's place, the field angle and the
// semi-diameters are not published: they are the prescription file's choices and derivations.
import { lensbench } from "../lensbench.grammar.js";

export default ($) => lensbench("sonnar")
  .param("field", { value: 10, min: 0, max: 25 })
  .param("fnumber", { value: 2, min: 1, max: 22 })
  .image(36, 24)
  .surface(57.0, { thickness: 8.0, glass: "619605", semi: 34.5 })
  .surface(146.3, { thickness: 0.4, semi: 31.5 })
  .surface(36.2, { thickness: 10.0, glass: "671473", semi: 31.5 })
  .surface(110.0, { thickness: 6.0, glass: "465657", semi: 25.5 })
  .surface(-300.0, { thickness: 6.8, glass: "689312", semi: 21.5 })
  .surface(23.7, { thickness: 7.5, semi: 18.0 })
  .surface(0, { thickness: 7.5, semi: 15.0, stop: true })
  .surface(200.0, { thickness: 2.0, glass: "565558", semi: 16.0 })
  .surface(30.7, { thickness: 12.0, glass: "671473", semi: 16.5 })
  .surface(-152.64, { semi: 17.0 });
