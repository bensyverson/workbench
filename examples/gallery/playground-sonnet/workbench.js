import { workbench, page } from "kit/workbench";
import { langplay } from "langplay";

export default ($) => {
  const lp = langplay("lp");
  return workbench("langplay")
    .part(lp)
    .wire(page.out.source, lp.in.source)
    .wire(page.out.grammar, lp.in.grammar)
    .clock("none")
    .show(lp);
};
