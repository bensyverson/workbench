import { fm } from "../fm.grammar.js";

// a modulates b and b modulates a: the Grammar refuses it with A001.
export default ($) => fm("cycle")
  .param("sampleRate", { value: 44100, min: 8000, max: 96000 })
  .param("voices", { value: 4, min: 1, max: 16 })
  .env("amp", { attack: 0.005, decay: 0.05, sustain: 1, release: 0.1 })
  .op("a", { ratio: 1, level: 1, feedback: 0 }, "amp")
  .op("b", { ratio: 2, level: 1, feedback: 0 }, "amp")
  .mod("a", "b")
  .mod("b", "a")
  .heard("a")
  .phrase([{ note: 57, velocity: 0.8, start: 0, duration: 0.5 }]);
