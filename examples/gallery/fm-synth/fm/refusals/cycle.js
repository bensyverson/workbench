import { fm } from "../fm.grammar.js";

// a modulates b and b modulates a: the Grammar refuses it with A001.
export default ($) => fm("cycle")
  .settings({ sampleRate: 44100, voices: 4, bits: 16, gain: 0.5, transpose: 0, stretch: 1, probe: 0.1, window: 20 })
  .env("amp", { attack: 0.005, decay: 0.05, sustain: 1, release: 0.1 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "amp")
  .op("b", { ratio: 2, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "amp")
  .mod("a", "b", 1)
  .mod("b", "a", 1)
  .heard("a")
  .phrase([{ note: 57, velocity: 0.8, start: 0, duration: 0.5 }]);
