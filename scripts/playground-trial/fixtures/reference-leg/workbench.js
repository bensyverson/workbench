// @ts-nocheck
import { workbench, page } from "kit/workbench";
import { calc } from "calc";

export default () => {
  const playground = calc("sandbox");
  return workbench("playground").part(playground)
    .wire(page.out.source, playground.in.source)
    .wire(page.out.grammar, playground.in.grammar)
    .clock("none")
    .show({ dir: "row", items: [
      { share: 1, cell: "controls" },
      { share: 1, cell: { tabs: [playground.view.ast, playground.view.result] } },
    ] });
};
