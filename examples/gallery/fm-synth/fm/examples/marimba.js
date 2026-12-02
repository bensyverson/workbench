import { fm } from "../fm.grammar.js";

// A short modulator at four times the note gives the wooden attack; a quiet ratio-3.9 partial
// adds the bar's inharmonic overtone.
export default ($) => fm("marimba")
  .settings({ sampleRate: 44100, voices: 8, bits: 16, gain: 0.45, transpose: 0, stretch: 1, probe: 0.02, window: 15 })
  .env("bar", { attack: 0.001, decay: 0.9, sustain: 0, release: 0.2 })
  .env("knock", { attack: 0.001, decay: 0.05, sustain: 0, release: 0.05 })
  .env("over", { attack: 0.001, decay: 0.15, sustain: 0, release: 0.1 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "bar")
  .op("m", { ratio: 4, level: 1.4, feedback: 0, detune: 0, fixed: 0, vel: 0.7 }, "knock")
  .op("c", { ratio: 3.9, level: 0.18, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "over")
  .mod("m", "a", 1)
  .heard("a")
  .heard("c")
  .phrase([
    { note: 60, velocity: 0.8, start: 0, duration: 0.2 },
    { note: 64, velocity: 0.7, start: 0.25, duration: 0.2 },
    { note: 67, velocity: 0.7, start: 0.5, duration: 0.2 },
    { note: 72, velocity: 0.8, start: 0.75, duration: 0.2 },
    { note: 67, velocity: 0.6, start: 1, duration: 0.2 },
    { note: 64, velocity: 0.6, start: 1.25, duration: 0.2 },
    { note: 60, velocity: 0.9, start: 1.5, duration: 0.6 },
  ]);
