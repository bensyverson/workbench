import { screen } from "../lang.grammar.js";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const kit = drums("kit").pad("kick", { decay: 0.2 });
  const beat = loops("beat")
    .plays(lead)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .mark("bar", lead.in.note, { pitch: 57, velocity: 0.8 })
    .mark("bar", kit.in.hit, { drum: "kick" });
  return screen("one")
    .part(beat)
    .part(lead)
    .part(kit)
    .wireEach(beat.out.sends);
};
