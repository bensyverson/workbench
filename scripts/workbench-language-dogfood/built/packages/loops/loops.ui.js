import { defineUI } from "kit/define";
import { loops } from "./loops.grammar.js";

export const loopsUI = defineUI(loops, {
  views: { marks: { render: "./marks.js", frame: "roll", label: "Marks" } },
  grips: { move: { each: "marks", kind: "length", at: (m) => [m.at + 0.5, m.row + 0.5], axis: () => [1, 0], to: (m) => m.target, step: 1, label: "beat" } },
});
