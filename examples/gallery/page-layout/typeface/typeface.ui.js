import { defineUI } from "kit/define";
import { typeface } from "./typeface.grammar.js";

export const typefaceUI = defineUI(typeface, {
  views: { specimen: { render: "./specimen.js", label: "Typeface" } },
  controls: {
    choose: { kind: "record", label: "Face" },
    widen: { kind: "number", label: "Width", min: 0.5, max: 1.8, value: 1, step: 0.01 },
    tracking: { kind: "number", label: "Tracking", min: -60, max: 200, value: 0, step: 1 },
    leading: { kind: "number", label: "Line spacing", min: 0.8, max: 2.2, value: 1, step: 0.01 },
    wordspace: { kind: "number", label: "Word space", min: 0.4, max: 3, value: 1, step: 0.05 },
    glyph: { kind: "record", label: "Character" },
    nudge: { kind: "number", label: "Character width", min: -300, max: 600, value: 0, step: 5 },
    reset: { kind: "record", label: "Reset" },
  },
});
