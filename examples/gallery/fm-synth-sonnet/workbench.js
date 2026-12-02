import { workbench } from "kit/workbench";
import { fm } from "fm";

// One patch on the page: an electric-piano-ish pair with a little feedback on the modulator.
export default ($) => {
  const synth = fm("epiano")
    .param("sampleRate", { value: 44100, min: 8000, max: 96000 })
    .param("voices", { value: 4, min: 1, max: 16 })
    .env("amp", { attack: 0.005, decay: 0.4, sustain: 0.4, release: 0.3 })
    .op("a", { ratio: 1, level: 1, feedback: 0 }, "amp")
    .op("m", { ratio: 14, level: 0.8, feedback: 0.2 }, "amp")
    .op("c", { ratio: 1, level: 0.5, feedback: 0 }, "amp")
    .mod("m", "a")
    .heard("a")
    .heard("c")
    .phrase([
      { note: 60, velocity: 0.8, start: 0, duration: 0.5 },
      { note: 64, velocity: 0.8, start: 0.5, duration: 0.5 },
      { note: 67, velocity: 0.8, start: 1, duration: 1 },
    ]);
  return workbench("fmsynth")
    .part(synth)
    .clock("none")
    .show(synth);
};
