import { defineUI } from "kit/define";
import { yard } from "./yard.grammar.js";

// One framed render view. The Control's record is the input's own, its point in the view's frame.
export const yardUI = defineUI(yard, {
  views: { lot: { render: "./yard-lot.js", label: "Yard", frame: "lot" } },
  controls: { move: { kind: "record", label: "Move a truck" } },
});
