import { tone } from "tone";
import { orbits } from "../lang.grammar.js";

const sine = tone("sine").wave("sine").level(0.5);
const saw = tone("saw").wave("saw").level(0.4);

export default ($) => orbits("three")
  .instrument(sine)
  .instrument(saw)
  .orbit("a", { radius: 1, period: 4 })
  .orbit("b", { radius: 2, period: 3 })
  .orbit("c", { radius: 3, period: 8 })
  .marker({ orbit: "a", angle: 0, plays: sine.in.note, sends: { pitch: 60, velocity: 0.7 } })
  .marker({ orbit: "b", angle: 90, plays: saw.in.note, sends: { pitch: 55, velocity: 0.5 } })
  .marker({ orbit: "c", angle: 270, plays: sine.in.note, sends: { pitch: 72, velocity: 0.4 } });
