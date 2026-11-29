import { defineUI } from "kit/define";
import { lens } from "./lens.grammar.js";

// The page: the cross-section on the stage; the aperture and field angle as
// number controls (each named by the Event input it plays); one grip per curved
// surface, dragged radially to change its radius; the focal lengths as stats.
export const lensUI = defineUI(lens, {
  stage: { draw: "view" },
  controls: {
    aperture: { kind: "number", label: "f-number", min: 1, max: 22, value: 1.4, curve: "log" },
    field: { kind: "number", label: "field half-angle (deg)", min: 0, max: 21, value: 10 },
  },
  grips: {
    radius: {
      each: "grips",
      kind: "length",
      at: (g) => [g.x, g.y],
      axis: (g) => [g.ux, g.uy],
      to: (g) => "arg." + g.addr,
      label: "radius",
    },
  },
  tiles: {
    focus: {
      title: "Focus",
      place: { splitLeft: "stage", size: 0.3 },
      body: [
        { kind: "stat", label: "EFL (mm)", value: (s) => s.efl },
        { kind: "stat", label: "BFL (mm)", value: (s) => s.bfl },
      ],
    },
  },
});
