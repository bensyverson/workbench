import { screen } from "../lang.grammar.js";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

export default ($) => {
  const lead = tone("lead").wave("saw");
  const pad = tone("pad").wave("sine");
  const third = tone("third").wave("sine");
  const kit = drums("kit").pad("kick", { decay: 0.2 });
  const beat = loops("beat")
    .plays(lead)
    .plays(pad)
    .plays(kit)
    .ring("bar", { beats: 4 })
    .mark("bar", lead.in.note, { pitch: 57, velocity: 0.8 })
    .mark("bar", pad.in.note, { pitch: 64, velocity: 0.5 })
    .mark("bar", kit.in.hit, { drum: "kick" });
  return screen("three")
    .part(beat)
    .part(lead)
    .part(pad)
    .part(third)
    .part(kit)
    .wireEach(beat.out.sends)
    .wire(beat.out.sends.lead.note, third.in.note)
    .leave(beat.out.sends.pad.note);
};
