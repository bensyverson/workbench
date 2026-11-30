import { compose } from "kit/compose";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

// One loops plays two tones and one drum machine. A third tone is not played by the loops.
// The marks' notes for the first tone go to the third tone; the second tone's notes go nowhere
// on purpose; the drums get their hits as marked.
export default ($) => {
  const lead = tone("lead").wave("saw");
  const pad = tone("pad").wave("sine");
  const spare = tone("spare").wave("saw");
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
    .mark("bar", kit.in.hit, { drum: "hat" });

  return compose("play3")
    .part(sequencer)
    .part(lead)
    .part(pad)
    .part(spare)
    .part(kit)
    .wire(sequencer.out.sends.lead.note, spare.in.note)  // the lead's notes go to the spare tone instead
    .leave(sequencer.out.sends.pad.note)                 // the pad's notes are left undelivered on purpose
    .wire(sequencer.out.sends.kit.hit, kit.in.hit);      // the hits reach the drums as marked
};
