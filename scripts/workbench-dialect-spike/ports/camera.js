// scripts/camera-trial/fixtures/leg/workbench.js (the reduced Virtual Camera reference) as a one-file workbench
// Program. A part's name is an identifier (Ben's ruling, 2026-11-29), so the lens is `gauss`, not `double-gauss`.
import { workbench } from "workbench";
import { lensbench } from "lensbench";
import { camera } from "camera";

export default ($) => {
  const gauss = lensbench("gauss")
    .param("field", { value: 10, min: 0, max: 25 })
    .param("fnumber", { value: 2.8, min: 1, max: 22 })
    .image(36, 24)
    .surface(83.6, { thickness: 10.75, glass: "642480", semi: 44.5 })
    .surface(321.0, { thickness: 1.65, semi: 41.0 })
    .surface(44.8, { thickness: 15.55, glass: "623569", semi: 40.5 })
    .surface(-1150.0, { thickness: 5.05, glass: "576412", semi: 31.0 })
    .surface(28.3, { thickness: 9.45, semi: 27.5 })
    .surface(0, { thickness: 9.45, semi: 23.5, stop: true })
    .surface(-38.5, { thickness: 5.05, glass: "673322", semi: 24.5 })
    .surface(50.5, { thickness: 21.22, glass: "642480", semi: 26.0 })
    .surface(-53.2, { thickness: 0.97, semi: 33.0 })
    .surface(106.0, { thickness: 13.9, glass: "642480", semi: 33.5 })
    .surface(-120.0, { semi: 33.0 });
  const cam = camera("cam")
    .film(36, 24, { cols: 48, rows: 32, behind: 66.3 })
    .light(300, 200, 10000, 450)
    .light(-900, 100, 6000, 650)
    .disc(-200, -300, 4000, { radius: 250, wavelength: 540 });
  return workbench("camera-bench")
    .clock("display")
    .part(gauss)
    .part(cam)
    .edge(gauss.frame.mm, cam.frame.mm, { scale: 1, offset: 0 })
    .wire(gauss.out.lens, cam.in.lens)
    .split("root", "row", [3, 2], [gauss.view.section, cam.view.film])
    .show("root");
};
