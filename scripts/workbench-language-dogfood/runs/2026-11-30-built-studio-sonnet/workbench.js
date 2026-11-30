import { workbench, page } from "kit/workbench";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";
import { transport } from "transport";

const BEATS = 8;   // the length of the sequencer's ring and of the transport's bar

export default ($) => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const kit = drums("kit")
    .pad("kick", { decay: 0.3 })
    .pad("snare", { decay: 0.2 })
    .pad("hat", { decay: 0.05 });

  const seq = loops("seq")
    .plays(lead)
    .plays(bass)
    .plays(kit)
    .ring("main", { beats: BEATS })
    .mark("main", lead.in.note, { pitch: 64 }, { at: 0 })
    .mark("main", lead.in.note, { pitch: 67, velocity: 0.7 }, { at: 3 })
    .mark("main", bass.in.note, { pitch: 40 }, { at: 4 })
    .mark("main", kit.in.hit, { drum: "kick" }, { at: 0 })
    .mark("main", kit.in.hit, { drum: "snare" }, { at: 2 })
    .mark("main", kit.in.hit, { drum: "hat" }, { at: 5 });

  const head = transport("head").bar({ beats: BEATS, at: 0 });

  return workbench("studio")
    .part(seq).part(lead).part(bass).part(kit).part(head)
    .wireEach(seq.out.sends)
    .wire(seq.out.sends.kit.hit, kit.in.hit, { delay: true })
    .leave(seq.out.sends.bass.note)
    .wire(page.out.tempo, head.in.tempo)
    .edge(head.frame.bar, seq.frame.roll, "stretch")
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [seq.view.marks, { view: head.view.playhead, hits: "marked" }] } },
      { share: 1, cell: { tabs: ["controls", "readouts"] } },
    ] });
};
