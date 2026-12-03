import { typeface } from "../typeface.grammar.js";

export default ($) => typeface("mono")
  .face("typewriter", { family: "Courier New, Courier, monospace", line: 1200, ascent: 900, fallback: 600, widths: [] });
