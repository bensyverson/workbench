import { defineUI, split } from "kit/define";
import { roll } from "./roll.grammar.js";

export const rollUI = defineUI(roll, {
  views: {
    grid: { render: "./roll-grid.js", label: "Roll", frame: "grid" },
    bar: { render: "./roll-bar.js", label: "Scroll" },
  },
  layout: split("column", [6, 1], "grid", "bar"),
  controls: {
    cell: { kind: "vector", dims: 2, label: "cell", min: 0, max: 63, value: [0, 0] },
    scroll: { kind: "number", label: "first beat", min: 0, max: 48, step: 1, value: 0 },
  },
  grips: {
    length: { each: "notes", kind: "length", at: (n, s) => [n.start + n.length - s.scroll, n.pitch + 0.5], axis: () => [1, 0], to: (n) => n.at, label: "length" },
  },
});
