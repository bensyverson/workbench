import { pianoroll } from "../pianoroll.grammar.js";

export default ($) => pianoroll("Scale")
  .beats(16)
  .tempo(120)
  .group(4)
  .range({ low: "C3", high: "B4" })
  .note("C3", { at: 0, beats: 4 })
  .note("C4", { at: 0, beats: 1 })
  .note("D4", { at: 1, beats: 1 })
  .note("E4", { at: 2, beats: 1 })
  .note("F4", { at: 3, beats: 1 })
  .note("G3", { at: 4, beats: 4 })
  .note("G4", { at: 4, beats: 2 })
  .note("A4", { at: 6, beats: 2 })
  .note("C3", { at: 8, beats: 8 })
  .note("E4", { at: 8, beats: 8 });
