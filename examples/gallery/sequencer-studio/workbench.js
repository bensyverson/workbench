import { workbench, page } from "kit/workbench";
import { bounce } from "bounce";
import { roll } from "roll";

export default ($) => {
  const bells = bounce("bells")
    .param("gravity", { value: 90, min: 0, max: 250 })
    .param("bounce", { value: 1, min: 0.6, max: 1 })
    .ball("high", { kind: "circle", at: [20, 20], vel: [22, 0], size: 4, pitch: 72 })
    .ball("higher", { kind: "triangle", at: [75, 35], vel: [-17, 0], size: 4, pitch: 79 })
    .peg("left", { at: [32, 68], size: 6, pitch: 76 })
    .peg("right", { at: [70, 58], size: 5, pitch: 81 });
  const drums = bounce("drums")
    .param("gravity", { value: 140, min: 0, max: 250 })
    .param("bounce", { value: 1, min: 0.6, max: 1 })
    .ball("low", { kind: "square", at: [30, 45], vel: [31, 0], size: 6, pitch: 48 })
    .ball("mid", { kind: "square", at: [70, 65], vel: [-13, 0], size: 5, pitch: 55 })
    .peg("center", { at: [50, 80], size: 8, pitch: 52 });
  const piano = roll("piano")
    .param("seconds", { value: 6, min: 2, max: 20 })
    .range({ low: 48, high: 84 })
    .track("bells", { label: "Bells", hue: 45 })
    .track("drums", { label: "Drums", hue: 195 });
  return workbench("sequencer-studio")
    .part(bells).part(drums).part(piano)
    .wire(bells.out.note, piano.in.hit.bells)
    .wire(drums.out.note, piano.in.hit.drums)
    .wire(page.out.fling, bells.in.fling)
    .wire(page.out.fling, drums.in.fling)
    .wire(page.out.pop, bells.in.pop)
    .wire(page.out.pop, drums.in.pop)
    .wire(page.out["bells.shape"], bells.in.shape)
    .wire(page.out["drums.shape"], drums.in.shape)
    .wire(page.out["bells.pitch"], bells.in.pitch)
    .wire(page.out["drums.pitch"], drums.in.pitch)
    .wire(page.out["bells.clear"], bells.in.clear)
    .wire(page.out["drums.clear"], drums.in.clear)
    .wire(page.out.kick, bells.in.kick)
    .wire(page.out.kick, drums.in.kick)
    .wire(page.out.scale, piano.in.scale)
    .wire(page.out.freeze, piano.in.freeze)
    .wire(page.out.wipe, piano.in.wipe)
    .wire(page.out.mute, piano.in.mute)
    .show({ dir: "column", items: [
      { share: 5, cell: { dir: "row", items: [{ share: 1, cell: bells.view.box }, { share: 1, cell: drums.view.box }] } },
      { share: 4, cell: piano.view.keys },
      { share: 3, cell: { dir: "row", items: [{ share: 1, cell: bells.view.deck }, { share: 1, cell: piano.view.desk }, { share: 1, cell: drums.view.deck }] } },
    ] });
};
