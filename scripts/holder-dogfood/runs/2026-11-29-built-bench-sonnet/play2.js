import { compose } from "kit/compose";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

// A step sequencer plays two synths and one drum machine. The drums hear their hits one step late.
export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const kit = drums("kit")
    .pad("kick", { decay: 0.3 })
    .pad("snare", { decay: 0.2 });

  const song = loops("song")
    .plays(lead)
    .plays(bass)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .ring("half", { beats: 2 })
    .mark("half", lead.in.note, { pitch: 67 })
    .mark("bar", bass.in.note, { pitch: 36, velocity: 0.8 })
    .mark("bar", kit.in.hit, { drum: "kick" })
    .mark("half", kit.in.hit, { drum: "snare" });

  return compose("play2")
    .part(song).part(lead).part(bass).part(kit)
    // What reaches what: one line for each delivery.
    .wire(song.out.sends.lead.note, lead.in.note)
    .wire(song.out.sends.bass.note, bass.in.note)
    .wire(song.out.sends.kit.hit, kit.in.hit, { delay: true }); // one drums step late
};
