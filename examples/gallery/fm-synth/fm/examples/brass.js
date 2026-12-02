import { fm } from "../fm.grammar.js";

// The modulator's envelope swells slower than the carrier's, and harder keys open it further:
// the brightness-with-loudness of a brass note.
export default ($) => fm("brass")
  .settings({ sampleRate: 44100, voices: 4, bits: 16, gain: 0.4, transpose: 0, stretch: 1, probe: 0.3, window: 25 })
  .env("air", { attack: 0.06, decay: 0.2, sustain: 0.75, release: 0.2 })
  .env("bite", { attack: 0.12, decay: 0.3, sustain: 0.55, release: 0.15 })
  .op("a", { ratio: 1, level: 1, feedback: 0, detune: 0, fixed: 0, vel: 0.3 }, "air")
  .op("m", { ratio: 1, level: 3, feedback: 0, detune: 0, fixed: 0, vel: 0.9 }, "bite")
  .mod("m", "a", 1)
  .heard("a")
  .phrase([
    { note: 55, velocity: 0.6, start: 0, duration: 0.9 },
    { note: 62, velocity: 0.9, start: 1, duration: 0.9 },
    { note: 60, velocity: 0.75, start: 2, duration: 1.2 },
  ]);
