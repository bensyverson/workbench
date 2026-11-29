import { rover } from "../rover.grammar.js";

// One rover on an empty field: click the page, then drive it with the arrow keys or W, A, S and D.
export default ($) => rover("scout")
  .param("speed", { value: 30, min: 5, max: 80 })
  .field({ width: 160, height: 100 })
  .start({ at: [20, 50] });
