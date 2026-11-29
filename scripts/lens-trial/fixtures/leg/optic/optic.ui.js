import { defineUI } from "kit/define";
import { optic } from "./optic.grammar.js";

// The cross-section on the stage; a Grip at each surface's top edge drags its radius; Controls set the field and the
// f-number.
export const opticUI = defineUI(optic, {
  stage: { draw: "view" },
  controls: {
    field: { kind: "number", label: "field (deg)", min: 0, max: 20, value: 10 },
    aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 2 },
  },
  grips: {
    radius: { each: "surfaces", kind: "length", at: (sf) => [sf.z, -sf.semi], axis: () => [1, 0], to: (sf) => sf.radius, label: "radius" },
  },
});
