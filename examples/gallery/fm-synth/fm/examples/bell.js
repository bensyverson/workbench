import { fm } from "../fm.grammar.js";

// Inharmonic ratios (3.5, 7.1) make the clangorous partials of a struck bell.
export default ($) => fm("bell")
  .settings({ sampleRate: 44100, voices: 8, bits: 16, gain: 0.3, transpose: 0, stretch: 1, probe: 0.05, window: 12 })
  .env("ring", { attack: 0.001, decay: 3, sustain: 0, release: 2.5 })
  .env("clang", { attack: 0.001, decay: 1.2, sustain: 0, release: 1 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "ring")
  .op("m", { ratio: 3.5, level: 2.2, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "clang")
  .op("b", { ratio: 2.01, level: 0.5, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "ring")
  .op("n", { ratio: 7.1, level: 1.4, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "clang")
  .mod("m", "a", 1)
  .mod("n", "b", 1)
  .heard("a")
  .heard("b")
  .phrase([
    { note: 72, velocity: 0.9, start: 0, duration: 0.3 },
    { note: 79, velocity: 0.7, start: 0.8, duration: 0.3 },
    { note: 76, velocity: 0.7, start: 1.6, duration: 0.3 },
    { note: 84, velocity: 0.9, start: 2.4, duration: 0.3 },
  ]);
