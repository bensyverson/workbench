import { screen } from "../lang.grammar.js";
import { tone } from "tone";
import { drums } from "drums";
import { loops } from "loops";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const kit = drums("kit").pad("snare", { decay: 0.2 });
  const song = loops("song")
    .plays(lead)
    .plays(bass)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .mark("bar", lead.in.note, { pitch: 67 })
    .mark("bar", bass.in.note, { pitch: 43 })
    .mark("bar", kit.in.hit, { drum: "snare" });

  return screen("two")
    .part(song)
    .part(lead)
    .part(bass)
    .part(kit)
    .wireEach(song.out.sends)
    .wire(song.out.sends.kit.hit, kit.in.hit, { delay: true });
};
