import { orbits } from "../lang.grammar.js";
import { tone } from "tone";
import { drums } from "drums";
import { desk } from "desk";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const beat = drums("beat")
    .pad("kick", { decay: 0.3 })
    .pad("snare", { decay: 0.2 });

  const score = orbits("score")
    .tempo(110)
    .instrument(lead)
    .instrument(bass)
    .instrument(beat)
    .orbit("melody", { radius: 3, beats: 4 })
    .orbit("floor", { radius: 2, beats: 8 })
    .orbit("pulse", { radius: 1, beats: 2 })
    .marker("melody", 0, lead.in.note, { pitch: 57, velocity: 1 })
    .marker("melody", 135, lead.in.note, { pitch: 60, velocity: 0.7 })
    .marker("melody", 270, lead.in.note, { pitch: 64, velocity: 0.7 })
    .marker("floor", 0, bass.in.note, { pitch: 33, velocity: 1 })
    .marker("floor", 180, bass.in.note, { pitch: 29, velocity: 1 })
    .marker("pulse", 0, beat.in.hit, { drum: "kick" })
    .marker("pulse", 180, beat.in.hit, { drum: "snare" });

  return desk("trio")
    .part(lead)
    .part(bass)
    .part(beat)
    .part(score)
    .wire(score.out.play.beat.hit, beat.in.hit, { delay: true })
    .wireEach(score.out.play);
};
