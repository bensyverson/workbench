// @ts-nocheck: a leg's files import the kit by bare name and are judged by the trial's checker, not by tsc.
import { synth } from "../synth.grammar.js";

export default ($) => synth("feedback")
  .param("sampleRate", { value: 44100, min: 8000, max: 96000 })
  .param("voices", { value: 4, min: 1, max: 8 })
  .envelope("amp", { attack: 0.005, decay: 0.05, sustain: 1, release: 0.1 })
  .operator("a", { ratio: 1, level: 1, feedback: 1, env: "amp" })
  .output({ of: "a" })
  .phrase({ note: 69, velocity: 1, start: 0, duration: 1 });
