import { fm } from "../fm.grammar.js";

// Three carriers 6 cents apart share one soft modulator (ratio 2, cables to all three); the
// slow envelope swells in and out.
export default ($) => fm("pad")
  .settings({ sampleRate: 44100, voices: 8, bits: 16, gain: 0.22, transpose: 0, stretch: 1, probe: 1, window: 40 })
  .env("swell", { attack: 0.7, decay: 0.5, sustain: 0.8, release: 1.4 })
  .env("shade", { attack: 1.1, decay: 1, sustain: 0.5, release: 1.2 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: -6, fixed: 0, vel: 0.2 }, "swell")
  .op("b", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.2 }, "swell")
  .op("c", { ratio: 1, level: 1, feedback: 0, detune: 6, fixed: 0, vel: 0.2 }, "swell")
  .op("m", { ratio: 2, level: 0.8, feedback: 0, detune: 0, fixed: 0, vel: 0.3 }, "shade")
  .mod("m", "a", 1)
  .mod("m", "b", 1)
  .mod("m", "c", 1)
  .heard("a")
  .heard("b")
  .heard("c")
  .phrase([
    { note: 57, velocity: 0.7, start: 0, duration: 2.5 },
    { note: 60, velocity: 0.7, start: 0, duration: 2.5 },
    { note: 64, velocity: 0.7, start: 0, duration: 2.5 },
    { note: 53, velocity: 0.7, start: 3, duration: 2.5 },
    { note: 60, velocity: 0.7, start: 3, duration: 2.5 },
    { note: 65, velocity: 0.7, start: 3, duration: 2.5 },
  ]);
