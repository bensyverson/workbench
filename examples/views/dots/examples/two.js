import { dots } from "../dots.grammar.js";

// Two dots: drag one's handle to move it, and the Program's text follows.
export default ($) => dots("plot")
  .dot({ r: 6, at: [40, 50] })
  .dot({ r: 10, at: [120, 30] });
