import { workbench, page } from "kit/workbench";
import { lens } from "lens";
import { scene } from "scene";

export default () => {
  const camera = lens("camera")
    .start({ focal: 70, aperture: 1.4, focus: 1.5, sensor: 36 })
    .preset("portrait", { focal: 85, aperture: 1.4, focus: 1.5, sensor: 36 })
    .preset("deep", { focal: 35, aperture: 16, focus: 1.8, sensor: 36 })
    .preset("close", { focal: 100, aperture: 2.8, focus: 0.95, sensor: 36 })
    .preset("wide", { focal: 24, aperture: 2.8, focus: 1.5, sensor: 36 })
    .preset("tele", { focal: 135, aperture: 2, focus: 2.4, sensor: 36 })
    .preset("phone", { focal: 24, aperture: 1.8, focus: 1.5, sensor: 6.4 });

  const stage = scene("stage")
    .room({ eye: 0.5, backdrop: 12 })
    .shape("card", { kind: "card", x: -0.17, y: 0.42, z: 0.95, size: 0.15, color: "#4fd1ff" })
    .shape("ball", { kind: "ball", x: 0.06, y: 0.45, z: 1.5, size: 0.28, color: "#ff6a3d" })
    .shape("cone", { kind: "cone", x: 0.52, y: 0.3, z: 2.4, size: 0.6, color: "#7ddf64" })
    .shape("board", { kind: "card", x: -0.75, y: 0.6, z: 3.8, size: 0.6, color: "#f2d16b" })
    .shape("lampA", { kind: "lamp", x: 0.55, y: 1.3, z: 6.5, size: 0.07, color: "#ffd9a0" })
    .shape("lampB", { kind: "lamp", x: -0.35, y: 1.2, z: 7, size: 0.07, color: "#a0c8ff" })
    .shape("lampC", { kind: "lamp", x: 1.3, y: 0.95, z: 7.5, size: 0.08, color: "#ff90c0" });

  return workbench("virtual-camera")
    .part(camera).part(stage)
    .edge(camera.frame.mm, stage.frame.mm, { scale: 1 })
    .edge(camera.frame.dist, stage.frame.depth, { scale: 1 })
    .wire(camera.out.lens, stage.in.lens)
    .wire(stage.out.focusRequest, camera.in.focusOn, { delay: true })
    .wire(page.out.adjust, camera.in.adjust)
    .wire(page.out.choose, camera.in.choose)
    .wire(page.out.nudge, camera.in.nudge)
    .wire(page.out.move, stage.in.move)
    .wire(page.out.select, stage.in.select)
    .wire(page.out.edit, stage.in.edit)
    .wire(page.out.ask, stage.in.ask)
    .wire(page.out.tap, stage.in.tap)
    .wire(page.out.reset, stage.in.reset)
    .show({ dir: "row", items: [
      { share: 5, cell: { dir: "column", items: [
        { share: 5, cell: stage.view.picture },
        { share: 5, cell: stage.view.top },
      ] } },
      { share: 3, cell: { tabs: [camera.view.controls_panel, camera.view.iris] } },
      { share: 3, cell: stage.view.objects },
    ] });
};
