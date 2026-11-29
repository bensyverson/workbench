import { defineUI, split } from "kit/define";
import { lens } from "./lens.grammar.js";

// The bench is one render view in the bench's frame (lens-bench.js): it marks a handle for each Grip, and the kit
// drags them. Two Grips per lens: its rim drags the radius, its center the position, and each release is written back
// into the Program's text, to a whole unit (hold Alt for a finer one). The focus is the bench's own Control, on a param: its release is written back too.
export const lensUI = defineUI(lens, {
  views: {
    bench: { render: "./lens-bench.js", label: "Bench", frame: "u", reads: { count: (s) => s.lenses.length } },
  },
  layout: split("row", [3, 1], "bench", "controls"),
  controls: { focus: { kind: "number", min: 0, max: 10, value: 5, to: "param.focus", label: "Focus" } },
  grips: {
    radius: { each: "lenses", kind: "length", at: (l) => [l.x + l.r, l.y], axis: () => [1, 0], to: (l) => l.radius, step: 1, label: "radius" },
    move: { each: "lenses", kind: "translate", at: (l) => [l.x, l.y], to: (l) => l.at, step: 1, label: "position" },
  },
});
