import { defineUI, split } from "kit/define";
import { lens } from "./lens.grammar.js";

export const lensUI = defineUI(lens, {
  views: {
    section: { element: "lens-section", module: "./section-view.js", label: "Cross-section", frame: "section" },
  },
  layout: split("column", [4, 1], "section", "controls"),
  controls: {
    fieldAngle: {
      kind: "number", label: "Field half-angle (deg)", min: 0, max: 30, value: 10, step: 0.5, to: "param.field",
    },
    aperture: {
      kind: "number", label: "Aperture (f-number)", min: 1, max: 22, value: 2, step: 0.1, curve: "log", to: "param.fnumber",
    },
  },
  grips: {
    radius: { each: "handles", kind: "length", at: (h) => h.at, axis: (h) => h.axis, to: (h) => h.to, step: 0.1, label: "radius" },
  },
});
