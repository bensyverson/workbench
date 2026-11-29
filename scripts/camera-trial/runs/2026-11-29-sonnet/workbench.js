// A Double Gauss from the Lens package photographs a few lights through the camera package.
import { compose, page, split, tabs } from "kit/compose";
import { lensbench } from "lensbench";
import { filmcam } from "filmcam";

export default () => {
  const lens = lensbench("lens")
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
  const cam = filmcam("cam")
    .film({ width: 36, height: 24, cols: 96, rows: 64, behind: 66.3 })
    .light("blue", { x: -500, y: 300, distance: 4000, wavelength: 460, power: 1 })
    .light("red", { x: 500, y: 300, distance: 4000, wavelength: 640, power: 1 })
    .disc("green", { x: 0, y: -100, distance: 4000, radius: 220, wavelength: 540, power: 40 })
    .light("near", { x: -80, y: -50, distance: 800, wavelength: 590, power: 0.2 });
  return compose("virtual-camera")
    .part(lens)
    .part(cam)
    .part(page)
    .frame(lens.frame.mm, cam.frame.mm, { scale: 1, offset: 0 })
    .wire(lens.out.lens, cam.in.lens)
    .show(split("row", [0.5, 0.5],
      lens.view.section,
      split("column", [0.7, 0.3], cam.view.photo, tabs("controls", "editor", "diagnostics"))));
};
