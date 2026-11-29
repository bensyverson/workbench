// examples/views/workbench.js as a one-file workbench Program: the same parts, wires, edge and layout.
import { workbench, page } from "workbench";
import { dots } from "dots";
import { badge } from "badge";

export default ($) => {
  const plot = dots("plot")
    .dot({ r: 6, at: [40, 50] })
    .dot({ r: 10, at: [120, 30] });
  const note = badge("note");
  return workbench("views-fixture")
    .clock("display")
    .part(plot)
    .part(note)
    .wire(page.out.poke, plot.in.poke)
    .wire(plot.out.poked, note.in.n)
    .edge(note.frame.c, plot.frame.u, { scale: 10, offset: [100, 50] })
    .stack("main", [plot.view.field, note.view.label])
    .tabs("side", [plot.view.table, "controls"])
    .split("root", "row", [2, 1], ["main", "side"])
    .show("root");
};
