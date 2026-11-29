import { site } from "../site.grammar.js";

// A grid of samples, `rows` of four. The Program reads `rows` while it is built, so changing it builds the site again.
export default ($) => site("ground")
  .param("rows", { value: 2, min: 1, max: 6 })
  .param("reach", { value: 6, min: 2, max: 20 })
  .size({ width: 160, height: 100 })
  .grid({ rows: $.rows, cols: 4 });
