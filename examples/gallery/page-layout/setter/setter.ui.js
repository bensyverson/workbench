import { defineUI } from "kit/define";
import { setter } from "./setter.grammar.js";

export const setterUI = defineUI(setter, {
  views: {
    draft: { render: "./draft.js", label: "Text and settings" },
    proof: { render: "./proof.js", label: "Pages" },
    desk: { render: "./desk.js", label: "Drag the page", frame: "desk" },
  },
  controls: {
    write: { kind: "text", label: "Text", max: 3000, lines: 8 },
  },
  grips: {
    measure: { kind: "length", label: "Measure", step: 1, at: (s, $) => [$.margin + $.measure, $.margin + $.height / 2], axis: (s, $) => [1, 0], to: (s, $) => "param.measure" },
    height: { kind: "length", label: "Page height", step: 1, at: (s, $) => [$.margin + $.measure / 2, $.margin + $.height], axis: (s, $) => [0, 1], to: (s, $) => "param.height" },
  },
});
