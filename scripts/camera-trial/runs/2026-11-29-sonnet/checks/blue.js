import { compose } from "kit/compose";
import { lensbench } from "lensbench";
import { filmcam } from "filmcam";

export default () => {
  const lens = lensbench("lens")
    .param("field", { value: 5, min: 0, max: 25 })
    .param("fnumber", { value: 1.6, min: 1, max: 22 })
    .image(36, 24)
    .surface(0, { thickness: 2, semi: 34, stop: true })
    .surface(135, { thickness: 9, glass: "689312", semi: 34 })
    .surface(-135, { semi: 34 });
  const cam = filmcam("cam")
    .film({ width: 36, height: 24, cols: 48, rows: 32, behind: 94.6 })
    .light("source", { x: 150, y: 100, distance: 10000, wavelength: 430 });
  return compose("blue")
    .part(lens).part(cam)
    .frame(lens.frame.mm, cam.frame.mm, { scale: 1, offset: 0 })
    .wire(lens.out.lens, cam.in.lens);
};
