import { workbench } from "kit/workbench";
import { loops } from "loops";
import { tone } from "tone";
import { drums } from "drums";
import { transport } from "transport";
import { problems } from "problems";

export default () => {
  const lead = tone("lead").wave("saw");
  const bass = tone("bass").wave("sine");
  const kit = drums("kit").pad("snare", { decay: 0.2 });
  const orbits = loops("orbits").plays(lead).plays(bass).plays(kit)
    .ring("main", { beats: 8 })
    .mark("main", lead.in.note, { pitch: 60 }, { at: 0 })
    .mark("main", bass.in.note, { pitch: 36 }, { at: 2 })
    .mark("main", kit.in.hit, { drum: "snare" }, { at: 4 });
  const head = transport("head").bar({ beats: 8, at: 0 });
  return workbench("studio")
    .part(lead).part(bass).part(kit).part(orbits).part(head)
    .wire(orbits.out.sends.kit.hit, kit.in.hit, { delay: true })
    .edge(head.frame.bar, orbits.frame.roll, "stretch")
    .show({ dir: "row", items: [
      { share: 3, cell: { stack: [orbits.view.marks, head.view.playhead] } },
      { share: 1, cell: { tabs: ["controls", "readouts"] } },
      { share: 2, cell: problems.view.worst },
    ] });
};
