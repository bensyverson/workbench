import { roll } from "../pianoroll.grammar.js";

export default ($) => roll("verse")
  .span(16)
  .tempo(120)
  .range({ low: 48, high: 72 })
  .note({ pitch: 60, start: 0, length: 2 })
  .note({ pitch: 64, start: 2, length: 2 });
