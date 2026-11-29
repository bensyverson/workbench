import { defineUI } from "kit/define";
import { lensbench } from "./lensbench.grammar.js";

export const lensbenchUI = defineUI(lensbench, {
  // The cross-section as a web view, in the Dialect's `view` frame: the element draws the state's own geometry and a
  // handle for each Grip. No read is needed: every point it draws is already in the state.
  views: {
    section: { element: "lensbench-section", module: "./lensbench-section.js", label: "Cross-section", frame: "view" },
  },
  controls: {
    field: { kind: "number", label: "Field angle (deg)", min: 0, max: 25, value: 10, step: 0.5, to: "param.field" },
    fnumber: { kind: "number", label: "Aperture (f-number)", min: 1, max: 22, value: 2, step: 0.1, curve: "log", to: "param.fnumber" },
  },
  grips: {
    radius: { each: "grips", kind: "length", label: "radius", step: 0.1,
      at: (g) => [g.x, g.y], axis: (g) => [g.ax, 0], to: (g) => g.to },
  },
  tiles: {
    lens: { title: "Lens", place: { splitLeft: "stage", size: 0.28 }, body: [
      { kind: "stat", label: "EFL (mm)", value: (s) => s.efl },
      { kind: "stat", label: "BFL (mm)", value: (s) => s.bfl },
      { kind: "stat", label: "f-number in use", value: (s) => s.fnumber },
      { kind: "stat", label: "image height at field (mm)", value: (s) => s.imageHeight },
      { kind: "stat", label: "half-angle the format needs (deg)", value: (s) => s.formatHalfAngle },
      { kind: "table", label: "surfaces", rows: "surfaces", columns: ["radius", "thickness", "glass", "semi"] },
    ] },
  },
});
