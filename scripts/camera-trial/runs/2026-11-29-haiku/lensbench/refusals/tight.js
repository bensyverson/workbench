import { lensbench } from "../lensbench.grammar.js";

export default ($) => lensbench("too-tight")
  .param("field", { value: 5, min: 0, max: 25 })
  .param("fnumber", { value: 4, min: 1, max: 22 })
  .image(36, 24)
  .surface(44.4, { thickness: 5, glass: "642480", semi: 44.5, stop: true })
  .surface(-50, { semi: 10 });
