import { orbits } from "../lang.grammar.js";
import { tone } from "tone";

export default ($) => {
  const lead = tone("lead").wave("sine").level(0.5);
  const bass = tone("bass").wave("saw").level(0.35);

  return orbits("clockwork")
    .instrument(lead)
    .instrument(bass)
    .orbit("low", { radius: 1, beats: 8 })
    .orbit("middle", { radius: 2, beats: 4 })
    .orbit("high", { radius: 3, beats: 3 })
    .marker("low", bass.in.note, { at: 0, send: { pitch: 36, velocity: 0.9 } })
    .marker("low", bass.in.note, { at: 180, send: { pitch: 43, velocity: 0.7 } })
    .marker("middle", bass.in.note, { at: 270, send: { pitch: 48, velocity: 0.5 } })
    .marker("middle", lead.in.note, { at: 90, send: { pitch: 64, velocity: 0.6 } })
    .marker("high", lead.in.note, { at: 0, send: { pitch: 72, velocity: 0.7 } })
    .marker("high", lead.in.note, { at: 240, send: { pitch: 79, velocity: 0.4 } });
};
