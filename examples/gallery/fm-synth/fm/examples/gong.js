import { fm } from "../fm.grammar.js";

// Two inharmonic pairs (modulators at 1.41 and 4.1, carriers at 1 and 2.76) and a long tail:
// a spectrum with no clear pitch. Try transpose -12 for a larger gong.
export default ($) => fm("gong")
  .settings({ sampleRate: 44100, voices: 4, bits: 16, gain: 0.3, transpose: 0, stretch: 1, probe: 0.4, window: 40 })
  .env("shimmer", { attack: 0.01, decay: 4, sustain: 0, release: 3 })
  .env("strike", { attack: 0.002, decay: 1.5, sustain: 0, release: 1 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.4 }, "shimmer")
  .op("m", { ratio: 1.41, level: 3, feedback: 0.3, detune: 0, fixed: 0, vel: 0.6 }, "strike")
  .op("b", { ratio: 2.76, level: 0.6, feedback: 0, detune: 0, fixed: 0, vel: 0.4 }, "shimmer")
  .op("n", { ratio: 4.1, level: 2, feedback: 0, detune: 0, fixed: 0, vel: 0.6 }, "strike")
  .mod("m", "a", 1)
  .mod("n", "b", 1)
  .heard("a")
  .heard("b")
  .phrase([
    { note: 48, velocity: 0.9, start: 0, duration: 0.2 },
    { note: 43, velocity: 0.7, start: 2.5, duration: 0.2 },
  ]);
