import { defineUI, split, tabs } from "kit/define";
import { bench } from "./bench.grammar.js";

// Two views: the cross-section (a framed render view with a handle per radius Grip) and the performance chart (an
// unframed one, with a native input bound to the sensor param); the generated Controls view beside them.
export const benchUI = defineUI(bench, {
  views: {
    section: { render: "./bench-section.js", label: "Section", frame: "mm" },
    performance: { render: "./bench-chart.js", label: "Performance" },
  },
  layout: split("row", [3, 1], tabs("section", "performance"), "controls"),
  controls: { aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 2 } },
  grips: {
    radius: { each: "surfaces", kind: "length", at: (sf) => [sf.z, -sf.semi], axis: () => [1, 0], to: (sf) => sf.radius, label: "radius" },
  },
});
