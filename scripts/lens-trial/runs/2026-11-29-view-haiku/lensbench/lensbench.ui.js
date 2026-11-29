import { defineUI } from "kit/define";
import { lensbench } from "./lensbench.grammar.js";

// The cross-section is a web view, drawn by section.js. Its two Controls are part-local: each writes
// its literal into the Program's text, so a rebuild of the lens follows. The radius Grip is one per
// curved surface, and its target is that surface's radius argument, named in the state.
export const lensbenchUI = defineUI(lensbench, {
  views: {
    section: {
      element: "lensbench-section",
      module: "./section.js",
      label: "Cross-section",
      frame: "section",
    },
  },
  controls: {
    aperture: { kind: "number", label: "f-number", min: 1, max: 16, value: 1.4, step: 0.1, to: "arg.lens.aperture:0" },
    fieldAngle: { kind: "number", label: "field half-angle (degrees)", min: 0, max: 30, value: 10, step: 0.5, to: "arg.lens.fieldAngle:0" },
  },
  grips: {
    radius: {
      each: "curves",
      kind: "scale",
      at: (c) => [c.rx, c.ry],
      center: (c) => [c.cx, c.cy],
      to: (c) => c.target,
      label: "radius",
    },
  },
});
