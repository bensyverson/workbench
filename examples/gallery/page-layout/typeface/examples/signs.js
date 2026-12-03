import { typeface } from "../typeface.grammar.js";

export default ($) => typeface("signs")
  .face("narrow", {
    family: "Arial Narrow, Arial, sans-serif", line: 1100, ascent: 850, fallback: 450,
    widths: [{ chars: " .,:;!'il|", width: 200 }, { chars: "mwMW@", width: 720 }],
  })
  .face("broad", {
    family: "Verdana, sans-serif", line: 1300, ascent: 950, fallback: 640,
    widths: [{ chars: " .,:;!'il|", width: 330 }, { chars: "mwMW@", width: 950 }],
  })
  .start("broad");
