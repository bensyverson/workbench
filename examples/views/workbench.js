import { compose, page, split, stack, tabs } from "kit/compose";
import { dots } from "dots";
import { badge } from "badge";

// The view-contract fixture: two packages, each with a web view. The badge is stacked over the field, placed by the
// frame edge (ten field units a cell, its corner at the field's center), and shows the field's poke count, which
// reaches it over a wire. The field's table and the generated controls share tabs beside them.
export default () => {
  const plot = dots("plot")
    .dot({ r: 6, at: [40, 50] })
    .dot({ r: 10, at: [120, 30] });
  const note = badge("note");
  return compose("views-fixture").part(plot).part(note)
    .wire(page.out.poke, plot.in.poke)
    .wire(plot.out.poked, note.in.n)
    .frame(note.frame.c, plot.frame.u, { scale: 10, offset: [100, 50] })
    .show(split("row", [2, 1],
      stack(plot.view.field, note.view.label),
      tabs(plot.view.table, "controls")));
};
