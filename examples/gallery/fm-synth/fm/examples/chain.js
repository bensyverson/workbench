import { fm } from "../fm.grammar.js";

// A serial stack, d to c to b to a: each stage modulates the next, so sidebands pile on sidebands.
// Lower a level to calm it; raise one to make it harsher.
export default ($) => fm("chain")
  .settings({ sampleRate: 44100, voices: 4, bits: 16, gain: 0.35, transpose: 0, stretch: 1, probe: 0.1, window: 20 })
  .env("amp", { attack: 0.005, decay: 0.8, sustain: 0.3, release: 0.3 })
  .env("bright", { attack: 0.005, decay: 0.5, sustain: 0.2, release: 0.2 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.4 }, "amp")
  .op("b", { ratio: 1, level: 1.2, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "bright")
  .op("c", { ratio: 2, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "bright")
  .op("d", { ratio: 3, level: 0.8, feedback: 0, detune: 0, fixed: 0, vel: 0.5 }, "bright")
  .mod("d", "c", 1)
  .mod("c", "b", 1)
  .mod("b", "a", 1)
  .heard("a")
  .phrase([
    { note: 48, velocity: 0.8, start: 0, duration: 0.6 },
    { note: 55, velocity: 0.8, start: 0.7, duration: 0.6 },
    { note: 60, velocity: 0.9, start: 1.4, duration: 1 },
  ]);
