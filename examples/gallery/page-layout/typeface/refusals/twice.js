import { typeface } from "../typeface.grammar.js";

export default ($) => typeface("twice")
  .face("odd", { family: "serif", line: 1200, ascent: 900, fallback: 500, widths: [{ chars: "ab", width: 400 }, { chars: "b", width: 500 }] });
