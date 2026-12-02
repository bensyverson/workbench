import { fm } from "../fm.grammar.js";

// Modulator at the same pitch with feedback: a growl that closes as the modulator's envelope falls.
export default ($) => fm("bass")
  .settings({ sampleRate: 44100, voices: 2, bits: 16, gain: 0.45, transpose: 0, stretch: 1, probe: 0.04, window: 30 })
  .env("pluck", { attack: 0.002, decay: 0.4, sustain: 0.5, release: 0.15 })
  .env("growl", { attack: 0.002, decay: 0.2, sustain: 0.25, release: 0.1 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.4 }, "pluck")
  .op("m", { ratio: 1, level: 2.4, feedback: 0.7, detune: 0, fixed: 0, vel: 0.7 }, "growl")
  .mod("m", "a", 1)
  .heard("a")
  .phrase([
    { note: 36, velocity: 0.9, start: 0, duration: 0.4 },
    { note: 36, velocity: 0.7, start: 0.5, duration: 0.2 },
    { note: 43, velocity: 0.8, start: 1, duration: 0.4 },
    { note: 41, velocity: 0.8, start: 1.5, duration: 0.4 },
    { note: 38, velocity: 0.9, start: 2, duration: 0.8 },
  ]);
