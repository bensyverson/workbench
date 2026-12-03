import { workbench } from "kit/workbench";
import { langplay } from "langplay";

export default ($) => {
  const lp = langplay("lp");
  return workbench("langplay")
    .part(lp)
    .clock("none")
    .show(lp);
};
