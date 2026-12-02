import { fm } from "../fm.grammar.js";

// One operator and no cables: a pure sine, the place to start. Add an operator, a cable from
// it to "a", and raise its level to hear sidebands appear.
export default ($) => fm("sine")
  .settings({ sampleRate: 44100, voices: 4, bits: 16, gain: 0.5, transpose: 0, stretch: 1, probe: 0.1, window: 20 })
  .env("amp", { attack: 0.005, decay: 0.2, sustain: 0.8, release: 0.2 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "amp")
  .heard("a")
  .phrase([
    { note: 60, velocity: 0.8, start: 0.1, duration: 0.5 },
    { note: 64, velocity: 0.8, start: 0.6, duration: 0.5 },
    { note: 67, velocity: 0.8, start: 1.1, duration: 0.5 },
    { note: 72, velocity: 0.8, start: 1.6, duration: 0.8 },
  ]);
