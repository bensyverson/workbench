import { orbits } from "../lang.grammar.js";
import { tone } from "tone";

export default ($) => {
  const keys = tone("keys").wave("sine").level(0.5);

  return orbits("threeAgainstFour")
    .instrument(keys)
    .orbit("inner", { radius: 1, beats: 3 })
    .orbit("outer", { radius: 2, beats: 4 })
    .marker("inner", keys.in.note, { at: 0, send: { pitch: 67, velocity: 0.7 } })
    .marker("outer", keys.in.note, { at: 0, send: { pitch: 60, velocity: 0.9 } })
    .marker("outer", keys.in.note, { at: 180, send: { pitch: 64, velocity: 0.6 } });
};
