import { fm } from "../fm.grammar.js";

// Heavy feedback on the modulator makes it nearly a sawtooth; the short envelope plucks it.
export default ($) => fm("clav")
  .settings({ sampleRate: 44100, voices: 6, bits: 16, gain: 0.4, transpose: 0, stretch: 1, probe: 0.03, window: 18 })
  .env("string", { attack: 0.001, decay: 0.35, sustain: 0.08, release: 0.06 })
  .env("snap", { attack: 0.001, decay: 0.12, sustain: 0.05, release: 0.05 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.6 }, "string")
  .op("m", { ratio: 3, level: 2.2, feedback: 1.4, detune: 0, fixed: 0, vel: 0.8 }, "snap")
  .mod("m", "a", 1)
  .heard("a")
  .phrase([
    { note: 52, velocity: 0.9, start: 0, duration: 0.12 },
    { note: 52, velocity: 0.6, start: 0.25, duration: 0.12 },
    { note: 55, velocity: 0.8, start: 0.5, duration: 0.12 },
    { note: 52, velocity: 0.7, start: 0.75, duration: 0.12 },
    { note: 57, velocity: 0.9, start: 1, duration: 0.12 },
    { note: 55, velocity: 0.6, start: 1.25, duration: 0.12 },
    { note: 52, velocity: 0.9, start: 1.5, duration: 0.4 },
  ]);
