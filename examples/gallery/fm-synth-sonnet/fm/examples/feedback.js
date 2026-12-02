import { fm } from "../fm.grammar.js";

export default ($) => fm("feedback")
  .param("sampleRate", { value: 44100, min: 8000, max: 96000 })
  .param("voices", { value: 4, min: 1, max: 16 })
  .env("amp", { attack: 0.005, decay: 0.05, sustain: 1, release: 0.1 })
  .op("a", { ratio: 1, level: 1, feedback: 1 }, "amp")
  .heard("a")
  .phrase([
    { note: 57, velocity: 0.8, start: 0, duration: 0.5 },
  ]);
