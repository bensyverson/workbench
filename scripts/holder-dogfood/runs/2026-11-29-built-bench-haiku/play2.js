import { compose } from "kit/compose";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

// One loops plays two tones and one drum machine. Every delivery is one line below;
// the drums' line is the one that arrives a step late.
export default ($) => {
  const lead = tone("lead").wave("saw");
  const pad = tone("pad").wave("sine");
  const kit = drums("kit")
    .pad("kick", { decay: 0.3 })
    .pad("snare", { decay: 0.15 })
    .pad("hat", { decay: 0.05 });

  const sequencer = loops("sequencer")
    .plays(lead)
    .plays(pad)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .mark("bar", lead.in.note, { pitch: 60, velocity: 0.8 })
    .mark("bar", pad.in.note, { pitch: 48 })
    .mark("bar", kit.in.hit, { drum: "snare" });

  return compose("play2")
    .part(sequencer)
    .part(lead)
    .part(pad)
    .part(kit)
    .wire(sequencer.out.sends.lead.note, lead.in.note)                // the notes reach the lead tone
    .wire(sequencer.out.sends.pad.note, pad.in.note)                  // the notes reach the pad tone
    .wire(sequencer.out.sends.kit.hit, kit.in.hit, { delay: true });  // the hits reach the drums one step late
};
