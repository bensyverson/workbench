import { defineUI, split, tabs } from "kit/define";
import { lens } from "./lensbench.grammar.js";

export const lensUI = defineUI(lens, {
  views: {
    section: { render: "./section.view.js", label: "Cross-section", frame: "section" },
    fan: { render: "./chart.view.js", label: "Ray fan" },
  },
  layout: split("row", [3, 1], tabs("section", "fan"), "controls"),
  controls: {
    aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 2.8, step: 0.1, note: "the working f-number; the stop closes to match" },
    rays: { kind: "number", label: "rays per fan", min: 3, max: 15, value: 7, step: 2 },
    chart: { kind: "choice", label: "ray fan chart", options: ["both", "axial", "field"], value: "both" },
  },
  grips: {
    radius: {
      each: "surfaces",
      kind: "length",
      axis: () => [1, 0],
      label: "radius",
      at: (item) => [item.hx, item.hy],
      to: (item) => item.target,
    },
  },
});
