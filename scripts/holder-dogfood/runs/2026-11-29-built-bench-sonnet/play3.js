import { compose } from "kit/compose";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";

// A step sequencer plays two synths and one drum machine; a third synth, which it does not
// play, gets what was marked for the first. What was marked for the second goes nowhere.
export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const stand = tone("stand").wave("sine"); // not played by the song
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

  return compose("play3")
    .part(song).part(lead).part(bass).part(stand).part(kit)
    // What reaches what: one line for each thing the song sends.
    .wire(song.out.sends.lead.note, stand.in.note) // marked for lead, heard on stand
    .leave(song.out.sends.bass.note)               // marked for bass, left undelivered on purpose
    .wire(song.out.sends.kit.hit, kit.in.hit);
};
