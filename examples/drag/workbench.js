import { workbench, page } from "kit/workbench";
import { shelf } from "shelf";
import { yard } from "yard";

// The drag fixture: two parts, each with a record Control named move, so each part's is its own.
export default () => {
  const list = shelf("list").book({ on: 0 }).book({ on: 0 }).book({ on: 1 });
  const lot = yard("lot").truck({ at: [20, 20] }).truck({ at: [70, 40] });
  return workbench("drag-fixture").part(list).part(lot)
    .wire(page.out.move, list.in.move)
    .wire(page.out.move, lot.in.move)
    .show({ dir: "row", items: [{ share: 1, cell: list.view.list }, { share: 1, cell: lot.view.lot }] });
};
