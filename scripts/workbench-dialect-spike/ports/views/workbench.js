// examples/views/workbench.js, ported to the spike's workbench Dialect: the same parts, wires, edge and layout.
import { workbench } from "workbench";

export default ($) => workbench("views-fixture")
  .clock("display")
  .part("plot", { package: "dots", program: "parts/plot.js" })
  .part("note", { package: "badge", program: "parts/note.js" })
  .wire("page.out.poke", "plot.in.poke")
  .wire("plot.out.poked", "note.in.n")
  .edge("note.c", "plot.u", { scale: 10, offset: [100, 50] })
  .stack("main", ["plot.view.field", "note.view.label"])
  .tabs("side", ["plot.view.table", "controls"])
  .split("root", "row", [2, 1], ["main", "side"])
  .show("root");
