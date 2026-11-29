import { orbits } from "../lang.grammar.js";
import { tone } from "tone";

export default ($) => {
  const lead = tone("lead").wave("sine");

  return orbits("solo")
    .tempo(120)
    .instrument(lead)
    .orbit("slow", { radius: 2, beats: 4 })
    .orbit("quick", { radius: 1, beats: 1 })
    .marker("slow", 0, lead.in.note, { pitch: 48, velocity: 1 })
    .marker("slow", 180, lead.in.note, { pitch: 55, velocity: 0.8 })
    .marker("quick", 90, lead.in.note, { pitch: 72, velocity: 0.5 });
};
