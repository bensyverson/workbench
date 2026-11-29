import { defineUI } from "kit/define";
import { optic } from "./optic.grammar.js";

// The view-mode reference: the cross-section is a declared web view in the Dialect's frame, whose element draws a
// handle at each Grip (a surface's top edge drags its radius); Controls set the field and the f-number.
export const opticUI = defineUI(optic, {
  views: {
    section: { element: "optic-section", module: "./optic-section.js", label: "Section", frame: "mm", reads: { surfaces: (s) => s.surfaces.length } },
  },
  controls: {
    field: { kind: "number", label: "field (deg)", min: 0, max: 20, value: 10 },
    aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 2 },
  },
  grips: {
    radius: { each: "surfaces", kind: "length", at: (sf) => [sf.z, -sf.semi], axis: () => [1, 0], to: (sf) => sf.radius, label: "radius" },
  },
});
