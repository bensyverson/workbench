// The Virtual Camera page: a double Gauss lens (the Lens package's example, f/1.4) wired to a camera that photographs
// a blue light, a red light and a green disc. The lens's cross-section is on the left; the photograph on the right.
// Drag a radius in the cross-section and the photograph changes.
import { compose, split } from "kit/compose";
import { lensbench } from "lensbench";
import { camera } from "camera";

export default () => {
  const lens = lensbench("double-gauss")
    .param("field", { value: 10, min: 0, max: 25 })
    .param("fnumber", { value: 1.4, min: 1, max: 22 })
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
  const film = camera("film")
    .light({ x: -80, y: -60, distance: 1500, wavelength: 460 })
    .light({ x: 0, y: 150, distance: 3000, wavelength: 650 })
    .disc({ x: 120, y: 40, distance: 5000, radius: 40, wavelength: 530 })
    .film({ width: 36, height: 24, cols: 48, rows: 32, behind: 66.3 });
  return compose("virtual-camera")
    .part(lens).part(film)
    .frame(lens.frame.mm, film.frame.mm, { scale: 1, offset: 0 })
    .wire(lens.out.lens, film.in.lens)
    .show(split("row", [0.42, 0.58], lens.view.section, film.view.photo));
};
