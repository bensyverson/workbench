import { lensbench } from "../lensbench.grammar.js";

export default ($) => lensbench("bad-glass")
  .param("field", { value: 5, min: 0, max: 25 })
  .param("fnumber", { value: 4, min: 1, max: 22 })
  .image(36, 24)
  .surface(50, { thickness: 5, glass: "517642", semi: 10, stop: true })
  .surface(-50, { semi: 10 });
