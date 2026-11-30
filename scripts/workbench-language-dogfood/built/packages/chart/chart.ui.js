import { defineUI } from "kit/define";
import { chart } from "./chart.grammar.js";

// A bar is dragged by its top: two pixels up are one more.
export const chartUI = defineUI(chart, {
  views: { figure: { render: "./figure.js", frame: "plot", label: "Figure" } },
  grips: { height: { each: "bars", kind: "length", at: (b) => [b.x, 200 - b.value * 2], axis: () => [0, -2], to: (b) => b.target, step: 1, label: "value" } },
});
