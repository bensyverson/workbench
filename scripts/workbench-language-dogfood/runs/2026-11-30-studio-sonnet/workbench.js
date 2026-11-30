import { workbench, page } from "kit/workbench";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";
import { transport } from "transport";

// The length of the loop and of the bar, in beats.
const BEATS = 8;
// The number of .mark calls below: the sequencer draws one row per mark.
// Change it when you add or remove a mark, so the playhead still spans every row.
const ROWS = 7;

export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const kit = drums("kit")
    .pad("kick", { decay: 0.4 })
    .pad("snare", { decay: 0.2 })
    .pad("hat", { decay: 0.05 });

  const seq = loops("seq")
    .plays(lead)
    .plays(bass)
    .plays(kit)
    .ring("main", { beats: BEATS })
    .mark("main", lead.in.note, { pitch: 72 })
    .mark("main", lead.in.note, { pitch: 67, velocity: 0.6 })
    .mark("main", bass.in.note, { pitch: 36 })
    .mark("main", bass.in.note, { pitch: 43 })
    .mark("main", kit.in.hit, { drum: "kick" })
    .mark("main", kit.in.hit, { drum: "snare" })
    .mark("main", kit.in.hit, { drum: "hat" });

  const head = transport("head").bar({ beats: BEATS });

  return workbench("studio")
    .part(lead)
    .part(bass)
    .part(kit)
    .part(seq)
    .part(head)

    // Everything the marks send goes to the input it names, except the two lines after.
    .wireEach(seq.out.sends)
    // The drums receive their hits one step late.
    .wire(seq.out.sends.kit.hit, kit.in.hit, { delay: true })
    // On purpose: what the marks send to the bass goes nowhere.
    .leave(seq.out.sends.bass.note)

    // The person sets the tempo.
    .wire(page.out.tempo, head.in.tempo)

    // One time axis: beat 0 on beat 0, and the bar's height of 1 over all the rows.
    .edge(head.frame.bar, seq.frame.roll, { scale: [1, ROWS], offset: [0, 0] })

    .clock("display")

    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [
        seq.view.marks,
        { view: head.view.playhead, hits: "marked" },
      ] } },
      { share: 1, cell: { tabs: ["controls", "readouts"] } },
    ] });
};
