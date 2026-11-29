import { defineUI, split } from "kit/define";
import { optic } from "./optic.grammar.js";

// The render-mode reference: the cross-section is a render view in the Dialect's frame (a pure function that marks a
// handle at each Grip: a surface's top edge drags its radius), and a second render view with no frame holds native
// inputs bound to the Controls that set the field and the f-number.
export const opticUI = defineUI(optic, {
  views: {
    section: { render: "./optic-section.js", label: "Section", frame: "mm", reads: { surfaces: (s) => s.surfaces.length } },
    panel: { render: "./optic-panel.js", label: "Settings" },
  },
  layout: split("column", [5, 1], "section", "panel"),
  controls: {
    field: { kind: "number", label: "field (deg)", min: 0, max: 20, value: 10 },
    aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 2 },
  },
  grips: {
    radius: { each: "surfaces", kind: "length", at: (sf) => [sf.z, -sf.semi], axis: () => [1, 0], to: (sf) => sf.radius, label: "radius" },
  },
});
