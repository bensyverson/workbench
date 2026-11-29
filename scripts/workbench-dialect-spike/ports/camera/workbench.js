// scripts/camera-trial/fixtures/leg/workbench.js (the reduced Virtual Camera reference), ported to the spike's
// workbench Dialect. The lens and the camera are Program files of their own.
import { workbench } from "workbench";

export default ($) => workbench("camera-bench")
  .clock("display")
  .part("double-gauss", { package: "lensbench", program: "parts/double-gauss.js" })
  .part("cam", { package: "camera", program: "parts/cam.js" })
  .edge("double-gauss.mm", "cam.mm", { scale: 1, offset: 0 })
  .wire("double-gauss.out.lens", "cam.in.lens")
  .split("root", "row", [3, 2], ["double-gauss.view.section", "cam.view.film"])
  .show("root");
