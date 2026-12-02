import { fm } from "../fm.grammar.js";

export default ($) => fm("oneop")
  .param("sampleRate", { value: 44100, min: 8000, max: 96000 })
  .param("voices", { value: 4, min: 1, max: 16 })
  .env("amp", { attack: 0.02, decay: 0.05, sustain: 0.5, release: 0.1 })
  .op("a", { ratio: 1, level: 1, feedback: 0 }, "amp")
  .heard("a")
  .phrase([
    { note: 60, velocity: 0.8, start: 0, duration: 0.4 },
    { note: 64, velocity: 0.8, start: 0.5, duration: 0.4 },
  ]);
