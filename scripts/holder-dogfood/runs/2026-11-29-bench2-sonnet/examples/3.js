import { screen } from "../lang.grammar.js";
import { tone } from "tone";
import { drums } from "drums";
import { loops } from "loops";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const spare = tone("spare").wave("sine");
  const kit = drums("kit").pad("hat", { decay: 0.1 });
  const song = loops("song")
    .plays(lead)
    .plays(bass)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .mark("bar", lead.in.note, { pitch: 72 })
    .mark("bar", bass.in.note, { pitch: 36 })
    .mark("bar", kit.in.hit, { drum: "hat" });

  return screen("three")
    .part(song)
    .part(lead)
    .part(bass)
    .part(spare)
    .part(kit)
    .wireEach(song.out.sends)
    .wire(song.out.sends.lead.note, spare.in.note)
    .leave(song.out.sends.bass.note);
};
