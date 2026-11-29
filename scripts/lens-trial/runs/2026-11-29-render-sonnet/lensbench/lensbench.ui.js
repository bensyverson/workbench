import { defineUI, split } from "kit/define";
import { lens } from "./lensbench.grammar.js";

export const lensbenchUI = defineUI(lens, {
  views: {
    section: { render: "./section.view.js", label: "Cross-section", frame: "section" },
    panel: { render: "./panel.view.js", label: "Lens data" },
  },
  layout: split("column", [3, 2], "section", "panel"),
  controls: {
    field: { kind: "number", label: "Field angle (degrees off axis)", min: 0, max: 30, value: 10, step: 0.5 },
    fnumber: { kind: "number", label: "Aperture (f-number)", min: 1, max: 22, value: 2, step: 0.1 },
  },
  grips: {
    radius: {
      each: "handles", kind: "length", label: "Radius of curvature", step: 0.1,
      at: (h, s, $) => h.at,
      axis: (h, s, $) => [-1, 0],
      to: (h, s, $) => h.target,
    },
  },
});
