import { compose } from "kit/compose";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

// A step sequencer plays one synth and one drum machine. Everything arrives as marked.
export default ($) => {
  const lead = tone("lead").wave("saw");
  const kit = drums("kit")
    .pad("kick", { decay: 0.3 })
    .pad("snare", { decay: 0.2 });

  const song = loops("song")
    .plays(lead)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .ring("half", { beats: 2 })
    .mark("half", lead.in.note, { pitch: 60 })
    .mark("bar", kit.in.hit, { drum: "kick" })
    .mark("half", kit.in.hit, { drum: "snare" });

  return compose("play1")
    .part(song).part(lead).part(kit)
    // What reaches what: one line for each delivery.
    .wire(song.out.sends.lead.note, lead.in.note)
    .wire(song.out.sends.kit.hit, kit.in.hit);
};
