// A scene a person can read: a blue light and a red light off the axis, and a green disc, with a 36 by 24 mm film
// 66.3 mm behind the lens's last surface. The lens comes from a glue, on the wire.
import { camera } from "../camera.grammar.js";

export default () => camera("scene")
  .light({ x: -80, y: -60, distance: 1500, wavelength: 460 })
  .light({ x: 0, y: 150, distance: 3000, wavelength: 650 })
  .disc({ x: 120, y: 40, distance: 5000, radius: 40, wavelength: 530 })
  .film({ width: 36, height: 24, cols: 48, rows: 32, behind: 66.3 });
