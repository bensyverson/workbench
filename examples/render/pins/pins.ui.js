import { defineUI, split } from "kit/define";
import { pins } from "./pins.grammar.js";

// Two render views of one part: the board (an SVG in the board's frame, a handle per Grip) and the panel (HTML with
// native inputs, no frame). Each is a pure function of its snapshot; the kit's shell element does the rest.
export const pinsUI = defineUI(pins, {
  views: {
    board: { render: "./pins-board.js", label: "Board", frame: "u", reads: { count: (s) => s.pins.length } },
    panel: { render: "./pins-panel.js", label: "Panel" },
  },
  layout: split("row", [3, 2], "board", "panel"),
  controls: {
    title: { kind: "text", label: "Title", max: 24 },
    gain: { kind: "number", min: 0, max: 1, value: 0.5, step: 0.01, label: "Gain" },
    on: { kind: "toggle", value: false, label: "On" },
    mode: { kind: "choice", options: ["soft", "hard"], value: "soft", label: "Mode" },
  },
  grips: {
    move: { each: "pins", kind: "translate", at: (p) => [p.x, p.y], to: (p) => p.at, label: "position" },
    lean: { kind: "length", at: (s, $) => [100 + $.tilt, 90], axis: () => [1, 0], to: () => "param.tilt", label: "tilt" },
  },
});
