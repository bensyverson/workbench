import { camera } from "camera";

export default ($) => camera("cam")
  .film(36, 24, { cols: 48, rows: 32, behind: 66.3 })
  .light(300, 200, 10000, 450)
  .light(-900, 100, 6000, 650)
  .disc(-200, -300, 4000, { radius: 250, wavelength: 540 });
