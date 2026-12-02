import { fm } from "../fm.grammar.js";

// Two operator pairs: a bright tine (ratio 14, dying fast) over one voice, a soft body over a
// slightly detuned second.
export default ($) => fm("epiano")
  .settings({ sampleRate: 44100, voices: 6, bits: 16, gain: 0.4, transpose: 0, stretch: 1, probe: 0.06, window: 20 })
  .env("body", { attack: 0.003, decay: 1.4, sustain: 0.1, release: 0.35 })
  .env("tine", { attack: 0.001, decay: 0.25, sustain: 0.05, release: 0.2 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.6 }, "body")
  .op("m", { ratio: 14, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.8 }, "tine")
  .op("b", { ratio: 1, level: 0.7, feedback: 0, detune: 4, fixed: 0, vel: 0.6 }, "body")
  .op("n", { ratio: 1, level: 0.9, feedback: 0, detune: 0, fixed: 0, vel: 0.4 }, "body")
  .mod("m", "a", 1)
  .mod("n", "b", 1)
  .heard("a")
  .heard("b")
  .phrase([
    { note: 60, velocity: 0.8, start: 0, duration: 0.5 },
    { note: 64, velocity: 0.7, start: 0.5, duration: 0.5 },
    { note: 67, velocity: 0.75, start: 1, duration: 0.5 },
    { note: 72, velocity: 0.9, start: 1.5, duration: 1.5 },
  ]);
