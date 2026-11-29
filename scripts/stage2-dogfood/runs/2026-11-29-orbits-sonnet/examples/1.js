import { orbits } from "../lang.grammar.js";
import { tone } from "tone";

export default ($) => {
  const bell = tone("bell").wave("sine").level(0.6);

  return orbits("pulse")
    .instrument(bell)
    .orbit("ring", { radius: 1, beats: 4 })
    .marker("ring", bell.in.note, { at: 0, send: { pitch: 72, velocity: 0.8 } });
};
