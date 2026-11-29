import { tone } from "tone";
import { orbits } from "../lang.grammar.js";

const pad = tone("pad").wave("saw").level(0.3);

export default ($) => orbits("two")
  .instrument(pad)
  .orbit("fast", { radius: 1, period: 2 })
  .orbit("slow", { radius: 2, period: 6 })
  .marker({ orbit: "fast", angle: 0, plays: pad.in.note, sends: { pitch: 64, velocity: 0.6 } })
  .marker({ orbit: "fast", angle: 180, plays: pad.in.note, sends: { pitch: 67, velocity: 0.6 } })
  .marker({ orbit: "slow", angle: 90, plays: pad.in.note, sends: { pitch: 48, velocity: 0.9 } });
