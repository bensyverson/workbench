import { defineUI } from "kit/define";
import { lens } from "./lens.grammar.js";

// The cross-section view draws the lens; its handles are the Grip "radius", one per surface, at the
// surface's centre of curvature. The two Controls set the field angle and the f-number: each writes
// back to its param in the Program's text on release. Both also have a native input in the view.
export const lensUI = defineUI(lens, {
  views: {
    section: { render: "./view.js", label: "Cross-section", frame: "mm" },
  },
  controls: {
    field: { kind: "number", label: "Field angle (°)", min: 0, max: 20, step: 0.5, value: 10, to: "param.field" },
    fNumber: { kind: "number", label: "f-number", min: 0.9, max: 16, step: 0.1, value: 1.4, to: "param.fNumber" },
  },
  grips: {
    radius: {
      each: "handles",
      kind: "length",
      axis: (h) => [1, 0],
      at: (h) => h.at,
      to: (h) => h.target,
      label: "radius",
    },
  },
});
