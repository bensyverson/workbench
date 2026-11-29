import { orbits } from "../lang.grammar.js";
import { tone } from "tone";

export default ($) => {
  const lead = tone("lead").wave("sine");
  return orbits("one")
    .instrument(lead)
    .orbit("outer", { radius: 2, period: 4 })
    .orbit("inner", { radius: 1, period: 2 })
    .marker("m1", "outer", 0, lead.in.note, { pitch: 60 })
    .marker("m2", "outer", 180, lead.in.note, { pitch: 64, velocity: 0.5 })
    .marker("m3", "inner", 90, lead.in.bend, { value: 0.2 });
};
