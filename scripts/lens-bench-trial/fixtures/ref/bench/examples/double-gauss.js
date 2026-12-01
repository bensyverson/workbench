import { bench } from "../bench.grammar.js";

export default ($) => bench("doubleGauss")
  .param("sensor", { value: 43.3, min: 4, max: 80 })
  .surface({ radius: 83.6, thickness: 10.75, glass: "642480", semi: 44.5 })
  .surface({ radius: 321, thickness: 1.65, glass: "air", semi: 41 })
  .surface({ radius: 44.8, thickness: 15.55, glass: "623569", semi: 40.5 })
  .surface({ radius: -1150, thickness: 5.05, glass: "576412", semi: 31 })
  .surface({ radius: 28.3, thickness: 9.45, glass: "air", semi: 27.5 })
  .surface({ radius: 0, thickness: 9.45, glass: "air", semi: 23.5 })
  .surface({ radius: -38.5, thickness: 5.05, glass: "673322", semi: 24.5 })
  .surface({ radius: 50.5, thickness: 21.22, glass: "642480", semi: 26 })
  .surface({ radius: -53.2, thickness: 0.97, glass: "air", semi: 33 })
  .surface({ radius: 106, thickness: 13.9, glass: "642480", semi: 33.5 })
  .surface({ radius: -120, thickness: 0, glass: "air", semi: 33 })
  .stop({ index: 5 });
