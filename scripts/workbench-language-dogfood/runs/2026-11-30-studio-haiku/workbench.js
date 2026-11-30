import { workbench, page } from "kit/workbench";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";
import { transport } from "transport";

export default ($) => {
  const bass = tone("bass").wave("saw");
  const lead = tone("lead").wave("sine");
  const kit = drums("kit")
    .pad("kick", { decay: 0.4 })
    .pad("snare", { decay: 0.2 })
    .pad("hat", { decay: 0.05 });

  const seq = loops("seq")
    .plays(bass)
    .plays(lead)
    .plays(kit)
    .ring("main", { beats: 16 })
    .mark("main", bass.in.note, { pitch: 36 })
    .mark("main", lead.in.note, { pitch: 60 })
    .mark("main", kit.in.hit, { drum: "kick" });

  const beat = transport("beat").bar({ beats: 16 });

  return workbench("studio")
    .part(bass)
    .part(lead)
    .part(kit)
    .part(seq)
    .part(beat)
    .wire(page.out.tempo, beat.in.tempo)
    .wire(seq.out.sends.kit.hit, kit.in.hit, { delay: true })
    .leave(seq.out.sends.lead.note)
    .wireEach(seq.out.sends)
    .edge(beat.frame.bar, seq.frame.roll, "fit")
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [seq.view.marks, beat.view.playhead] } },
      { share: 1, cell: { tabs: ["controls", "readouts"] } },
    ] });
};
