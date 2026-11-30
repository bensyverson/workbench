import { compose } from "kit/compose";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

// One loops plays one tone and one drum machine. Its marks send notes to the tone
// and hits to the drums; each delivery is one line below.
export default ($) => {
  const lead = tone("lead").wave("saw");
  const kit = drums("kit")
    .pad("kick", { decay: 0.3 })
    .pad("snare", { decay: 0.15 })
    .pad("hat", { decay: 0.05 });

  const sequencer = loops("sequencer")
    .plays(lead)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .mark("bar", lead.in.note, { pitch: 60, velocity: 0.8 })
    .mark("bar", kit.in.hit, { drum: "kick" });

  return compose("play1")
    .part(sequencer)
    .part(lead)
    .part(kit)
    .wire(sequencer.out.sends.lead.note, lead.in.note)  // the marks' notes reach the tone
    .wire(sequencer.out.sends.kit.hit, kit.in.hit);     // the marks' hits reach the drums
};
