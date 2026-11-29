import { desk } from "desk";
import { orbits } from "../lang.grammar.js";
import { tone } from "tone";
import { drums } from "drums";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const pad = tone("pad").wave("sine");
  const kit = drums("kit")
    .pad("kick", { decay: 0.3 })
    .pad("snare", { decay: 0.15 });
  const song = orbits("song")
    .instrument(lead)
    .instrument(pad)
    .instrument(kit)
    .orbit("outer", { radius: 2, period: 4 })
    .orbit("inner", { radius: 1, period: 2 })
    .marker("m1", "outer", 0, lead.in.note, { pitch: 60 })
    .marker("m2", "outer", 180, pad.in.note, { pitch: 67, velocity: 0.4 })
    .marker("m3", "inner", 90, kit.in.hit, { drum: "kick" })
    .marker("m4", "inner", 270, kit.in.hit, { drum: "snare" });
  return desk("hear")
    .part(song)
    .part(lead)
    .part(pad)
    .part(kit)
    .wire(song.out.plays.kit.hit, kit.in.hit, { delay: true })
    .wireEach(song.out.plays);
};
