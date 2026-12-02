import { fm } from "../fm.grammar.js";

// One modulator with strong feedback feeds two carriers a few cents apart, so the lead beats.
export default ($) => fm("lead")
  .settings({ sampleRate: 44100, voices: 3, bits: 16, gain: 0.3, transpose: 0, stretch: 1, probe: 0.25, window: 25 })
  .env("hold", { attack: 0.02, decay: 0.3, sustain: 0.8, release: 0.25 })
  .env("edge", { attack: 0.01, decay: 0.5, sustain: 0.6, release: 0.2 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: -7, fixed: 0, vel: 0.3 }, "hold")
  .op("b", { ratio: 1, level: 1, feedback: 0, detune: 7, fixed: 0, vel: 0.3 }, "hold")
  .op("m", { ratio: 1, level: 1.8, feedback: 2.5, detune: 0, fixed: 0, vel: 0.6 }, "edge")
  .mod("m", "a", 1)
  .mod("m", "b", 1)
  .heard("a")
  .heard("b")
  .phrase([
    { note: 67, velocity: 0.8, start: 0, duration: 0.45 },
    { note: 70, velocity: 0.8, start: 0.5, duration: 0.45 },
    { note: 74, velocity: 0.9, start: 1, duration: 0.45 },
    { note: 72, velocity: 0.8, start: 1.5, duration: 0.2 },
    { note: 70, velocity: 0.7, start: 1.75, duration: 0.2 },
    { note: 67, velocity: 0.9, start: 2, duration: 1 },
  ]);
