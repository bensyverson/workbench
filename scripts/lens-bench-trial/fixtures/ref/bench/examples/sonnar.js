import { bench } from "../bench.grammar.js";

export default ($) => bench("sonnar")
  .param("sensor", { value: 43.3, min: 4, max: 80 })
  .surface({ radius: 57, thickness: 8, glass: "619605", semi: 34.5 })
  .surface({ radius: 146.3, thickness: 0.4, glass: "air", semi: 31.5 })
  .surface({ radius: 36.2, thickness: 10, glass: "671473", semi: 31.5 })
  .surface({ radius: 110, thickness: 6, glass: "465657", semi: 25.5 })
  .surface({ radius: -300, thickness: 6.8, glass: "689312", semi: 21.5 })
  .surface({ radius: 23.7, thickness: 7.5, glass: "air", semi: 18 })
  .surface({ radius: 0, thickness: 7.5, glass: "air", semi: 15 })
  .surface({ radius: 200, thickness: 2, glass: "565558", semi: 16 })
  .surface({ radius: 30.7, thickness: 12, glass: "671473", semi: 16.5 })
  .surface({ radius: -152.64, thickness: 0, glass: "air", semi: 17 })
  .stop({ index: 6 });
