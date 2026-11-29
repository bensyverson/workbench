// checks.json: chromatic, blue. One point of 430 nm light at (150, 100) mm, 10 m off, through a single thick
// lens of glass 689312 that does not correct for colour.
import { compose } from "kit/compose";
import { lensbench } from "lensbench";
import { camera } from "camera";

export default () => {
  const lens = lensbench("lens")
    .param("field", { value: 5, min: 0, max: 25 })
    .param("fnumber", { value: 1.6, min: 1, max: 22 })
    .image(36, 24)
    .surface(0, { thickness: 2, semi: 34, stop: true })
    .surface(135, { thickness: 9, glass: "689312", semi: 34 })
    .surface(-135, { semi: 34 });
  const film = camera("film")
    .light({ x: 150, y: 100, distance: 10000, wavelength: 430 })
    .film({ width: 36, height: 24, cols: 48, rows: 32, behind: 94.6 });
  return compose("blue")
    .part(lens).part(film)
    .frame(lens.frame.mm, film.frame.mm, { scale: 1, offset: 0 })
    .wire(lens.out.lens, film.in.lens);
};
