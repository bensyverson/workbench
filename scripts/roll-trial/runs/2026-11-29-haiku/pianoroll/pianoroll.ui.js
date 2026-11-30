import { defineUI } from "kit/define";
import { roll } from "./pianoroll.grammar.js";

export const pianorollUI = defineUI(roll, {
  views: {
    grid: { render: "./grid.view.js", label: "Piano roll" },
  },
  controls: {
    cell: { kind: "triggers", count: 128, label: "Cells (beat)" },
    handle: { kind: "triggers", count: 128, label: "Length handles (note id)" },
  },
});
