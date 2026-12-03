import { lens } from "../lens.grammar.js";

export default () => lens("camera")
  .start({ focal: 70, aperture: 1.4, focus: 1.5, sensor: 36 })
  .preset("portrait", { focal: 85, aperture: 1.4, focus: 1.5, sensor: 36 })
  .preset("deep", { focal: 35, aperture: 16, focus: 1.8, sensor: 36 })
  .preset("close", { focal: 100, aperture: 2.8, focus: 0.95, sensor: 36 })
  .preset("wide", { focal: 24, aperture: 2.8, focus: 1.5, sensor: 36 })
  .preset("tele", { focal: 135, aperture: 2, focus: 2.4, sensor: 36 })
  .preset("phone", { focal: 24, aperture: 1.8, focus: 1.5, sensor: 6.4 });
