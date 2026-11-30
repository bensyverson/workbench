import { defineUI } from "kit/define";
import { pianoroll } from "./pianoroll.grammar.js";

export const pianorollUI = defineUI(pianoroll, {
  views: {
    roll: { element: "pianoroll-grid", module: "./grid.js", label: "Piano roll" },
  },
  controls: {
    cell: { kind: "vector", label: "Click a cell [beat, pitch]", dims: 2, min: 0, max: 256, value: [0, 0], perFrame: 8 },
    stretch: { kind: "vector", label: "Drag a note's end [start, pitch, end]", dims: 3, min: 0, max: 256, value: [0, 0, 0], perFrame: 8 },
  },
});
