// A scene and a camera; the lens arrives on the camera's `lens` input from a glue.
import { filmcam } from "../filmcam.grammar.js";

export default () => filmcam("still-life")
  .film({ width: 36, height: 24, cols: 48, rows: 32, behind: 66.3 })
  .light("redLamp", { x: -300, y: 200, distance: 4000, wavelength: 640 })
  .disc("greenDisc", { x: 150, y: -100, distance: 4000, radius: 200, wavelength: 530, power: 8 });
