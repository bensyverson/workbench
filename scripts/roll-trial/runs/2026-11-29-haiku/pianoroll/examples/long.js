import { roll } from "../pianoroll.grammar.js";

// Ninety-six beats: wider than the view's cell, so it scrolls.
export default ($) => roll("long")
  .span(96)
  .tempo(96)
  .range({ low: 36, high: 71 })
  .note({ pitch: 36, start: 0, length: 4 })
  .note({ pitch: 43, start: 4, length: 4 })
  .note({ pitch: 48, start: 8, length: 8 })
  .note({ pitch: 55, start: 16, length: 4 })
  .note({ pitch: 60, start: 24, length: 16 })
  .note({ pitch: 67, start: 40, length: 8 })
  .note({ pitch: 60, start: 64, length: 12 })
  .note({ pitch: 64, start: 80, length: 16 });
