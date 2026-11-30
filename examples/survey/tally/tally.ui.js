import { defineUI } from "kit/define";
import { tally } from "./tally.grammar.js";

// One render view in the tally's own frame (tally-plate.js): a workbench stacks it over another package's view. Whether
// the tally is done is a read, so a test can ask for it; the view only colors by it.
export const tallyUI = defineUI(tally, {
  views: {
    plate: { render: "./tally-plate.js", label: "Tally", frame: "c", reads: { done: (s) => s.found > 0 && s.left === 0 } },
  },
});
