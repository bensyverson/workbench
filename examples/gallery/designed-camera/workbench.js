import { workbench } from "kit/workbench";
import { lens } from "lensbench";
import { scene } from "scene";

// Design a lens on the left; the scene on the right is photographed through it.
export default ($) => {
  // An f/2 double Gauss (W. Merté, US 1,786,916), set to focus 1.5 m away.
  const design = lens("design")
    .param("sensor", { value: 43.27, min: 5, max: 120 })
    .param("fnumber", { value: 2, min: 0.7, max: 22 })
    .param("objdist", { value: 1500, min: 150, max: 1000000 })
    .surface({ radius: 83.6, t: 10.75, glass: "642480", size: 44.5 })
    .surface({ radius: 321.0, t: 1.65, glass: "air", size: 41.0 })
    .surface({ radius: 44.8, t: 15.55, glass: "623569", size: 40.5 })
    .surface({ radius: -1150.0, t: 5.05, glass: "576412", size: 31.0 })
    .surface({ radius: 28.3, t: 9.45, glass: "air", size: 20.5 })
    .surface({ radius: 0, t: 9.45, glass: "air", size: 20.5, stop: true })
    .surface({ radius: -38.5, t: 5.05, glass: "673322", size: 20.5 })
    .surface({ radius: 50.5, t: 21.22, glass: "642480", size: 26.0 })
    .surface({ radius: -53.2, t: 0.97, glass: "air", size: 33.0 })
    .surface({ radius: 106.0, t: 13.9, glass: "642480", size: 33.5 })
    .surface({ radius: -120.0, glass: "air", size: 33.0 });

  const stage = scene("stage")
    .room({ eye: 0.5, backdrop: 12 })
    .shape("card", { kind: "card", x: -0.17, y: 0.42, z: 0.95, size: 0.15, color: "#4fd1ff" })
    .shape("ball", { kind: "ball", x: 0.06, y: 0.45, z: 1.5, size: 0.28, color: "#ff6a3d" })
    .shape("cone", { kind: "cone", x: 0.52, y: 0.3, z: 2.4, size: 0.6, color: "#7ddf64" })
    .shape("board", { kind: "card", x: -0.75, y: 0.6, z: 3.8, size: 0.6, color: "#f2d16b" })
    .shape("lampA", { kind: "lamp", x: 0.55, y: 1.3, z: 6.5, size: 0.07, color: "#ffd9a0" })
    .shape("lampB", { kind: "lamp", x: -0.35, y: 1.2, z: 7, size: 0.07, color: "#a0c8ff" })
    .shape("lampC", { kind: "lamp", x: 1.3, y: 0.95, z: 7.5, size: 0.08, color: "#ff90c0" });

  return workbench("designed-camera")
    .part(design).part(stage)
    .edge(design.frame.mm, stage.frame.mm, { scale: 1 })
    .edge(design.frame.ahead, stage.frame.depth, { scale: 0.001 })
    .wire(design.out.camera, stage.in.lens)
    // At a finite object distance the cross-section reaches far to the left of the lens, so it takes the full width.
    .show({ dir: "row", items: [
      { share: 10, cell: { dir: "column", items: [
        { share: 3, cell: design.view.section },
        { share: 7, cell: { dir: "row", items: [
          { share: 1, cell: { tabs: [design.view.prescription, design.view.spot, design.view.fan, design.view.mtf, design.view.aberr] } },
          { share: 1, cell: { dir: "column", items: [
            { share: 1, cell: stage.view.picture },
            { share: 1, cell: { tabs: [stage.view.top, stage.view.objects] } },
          ] } },
        ] } },
      ] } },
      { share: 2, cell: "controls" },
    ] });
};
