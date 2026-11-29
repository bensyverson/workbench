import { screen } from "../lang.grammar.js";
import { tone } from "tone";
import { drums } from "drums";
import { loops } from "loops";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const kit = drums("kit").pad("kick", { decay: 0.3 });
  const song = loops("song")
    .plays(lead)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .mark("bar", lead.in.note, { pitch: 60 })
    .mark("bar", kit.in.hit, { drum: "kick" });

  return screen("one")
    .part(song)
    .part(lead)
    .part(kit)
    .wireEach(song.out.sends);
};
