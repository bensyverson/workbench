import { workbench, page } from "kit/workbench";
import { langplay } from "langplay";

export default ($) => {
  const lp = langplay("lp");
  return workbench("langplay")
    .part(lp)
    .wire(page.out.source, lp.in.source)
    .wire(page.out.grammar, lp.in.grammar)
    .wire(page.out.pick, lp.in.pick)
    .wire(page.out.select, lp.in.select)
    .wire(page.out.depth, lp.in.depth)
    .wire(page.out.simplify, lp.in.simplify)
    .clock("none")
    .show(lp);
};
