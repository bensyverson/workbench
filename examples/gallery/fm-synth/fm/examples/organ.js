import { fm } from "../fm.grammar.js";

// No modulation at all: four carriers at 1, 2, 3 and 4 times the note, like drawbars. The
// first carries a little feedback for a touch of reed.
export default ($) => fm("organ")
  .settings({ sampleRate: 44100, voices: 6, bits: 16, gain: 0.25, transpose: 0, stretch: 1, probe: 0.3, window: 20 })
  .env("gate", { attack: 0.01, decay: 0, sustain: 1, release: 0.08 })
  .op("a", { ratio: 1, level: 1, feedback: 0.3, detune: 0, fixed: 0, vel: 0 }, "gate")
  .op("b", { ratio: 2, level: 0.6, feedback: 0, detune: 0, fixed: 0, vel: 0 }, "gate")
  .op("c", { ratio: 3, level: 0.35, feedback: 0, detune: 0, fixed: 0, vel: 0 }, "gate")
  .op("d", { ratio: 4, level: 0.25, feedback: 0, detune: 0, fixed: 0, vel: 0 }, "gate")
  .heard("a")
  .heard("b")
  .heard("c")
  .heard("d")
  .phrase([
    { note: 48, velocity: 0.8, start: 0, duration: 1.5 },
    { note: 55, velocity: 0.8, start: 0, duration: 1.5 },
    { note: 64, velocity: 0.8, start: 0, duration: 1.5 },
    { note: 53, velocity: 0.8, start: 1.6, duration: 1.5 },
    { note: 60, velocity: 0.8, start: 1.6, duration: 1.5 },
    { note: 65, velocity: 0.8, start: 1.6, duration: 1.5 },
  ]);
