import { fm } from "../fm.grammar.js";

// Fixed-frequency operators ignore the note, so the pitches below only choose when it ticks:
// a noisy, cymbal-like hit made of a feedback operator at 570 Hz modulating one at 340 Hz.
export default ($) => fm("hat")
  .settings({ sampleRate: 44100, voices: 6, bits: 16, gain: 0.3, transpose: 0, stretch: 1, probe: 0.01, window: 5 })
  .env("tick", { attack: 0.001, decay: 0.07, sustain: 0, release: 0.04 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 340, vel: 0.5 }, "tick")
  .op("m", { ratio: 1, level: 5, feedback: 3.5, detune: 0, fixed: 570, vel: 0.5 }, "tick")
  .mod("m", "a", 1)
  .heard("a")
  .phrase([
    { note: 60, velocity: 0.9, start: 0, duration: 0.05 },
    { note: 60, velocity: 0.5, start: 0.25, duration: 0.05 },
    { note: 60, velocity: 0.8, start: 0.5, duration: 0.05 },
    { note: 60, velocity: 0.5, start: 0.75, duration: 0.05 },
    { note: 60, velocity: 0.9, start: 1, duration: 0.05 },
    { note: 60, velocity: 0.6, start: 1.25, duration: 0.05 },
    { note: 60, velocity: 1, start: 1.5, duration: 0.3 },
  ]);
