import { tone } from "tone";
import { orbits } from "../lang.grammar.js";

const lead = tone("lead").wave("sine").level(0.5);

export default ($) => orbits("one")
  .instrument(lead)
  .orbit("spin", { radius: 1, period: 4 })
  .marker({ orbit: "spin", angle: 0, plays: lead.in.note, sends: { pitch: 60, velocity: 0.8 } });
