// The chromatic pair's blue half: one point of 430 nm light through a single lens of one glass, which nothing corrects.
import { compose } from "kit/compose";
import { lensbench } from "lensbench";
import { camera } from "camera";

export default () => {
  const lens = lensbench("singlet")
    .param("field", { value: 5, min: 0, max: 25 })
    .param("fnumber", { value: 1.6, min: 1, max: 22 })
    .image(36, 24)
    .surface(0, { thickness: 2, semi: 34, stop: true })
    .surface(135, { thickness: 9, glass: "689312", semi: 34 })
    .surface(-135, { semi: 34 });
  const cam = camera("cam")
    .film(36, 24, { cols: 48, rows: 32, behind: 94.6 })
    .light(150, 100, 10000, 430);
  return compose("blue").part(lens).part(cam)
    .frame(lens.frame.mm, cam.frame.mm, { scale: 1, offset: 0 })
    .wire(lens.out.lens, cam.in.lens)
    .show(lens);
};
